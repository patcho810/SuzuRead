use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use futures_util::StreamExt;
use reqwest::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use uuid::Uuid;

mod archive;
mod catalog;
mod local;

use archive::extract_dictionary_archive;
use catalog::{
    validate_catalog, validate_entry, validate_remote_url, DictionaryCatalog, CATALOG_SCHEMA,
    MAX_ARCHIVE_BYTES, MAX_EXTRACTED_BYTES,
};
pub use catalog::{DictionaryCatalogEntry, ResourceKind};
pub use local::LanguageCapability;

use crate::{
    db::dictionaries::{self, InstalledDictionary, InstalledDictionaryPublic},
    error::{AppError, Result},
    lexicon::{DictionaryLookupEntry, JmdictLexicon},
};

const DEFAULT_CATALOG_URL: &str =
    "https://github.com/patcho810/SuzuRead/releases/download/dictionary-catalog-v1/catalog.json";
const PROGRESS_EVENT: &str = "dictionary-install-progress";
const MAX_BATCH_TEXTS: usize = 256;
const MAX_BATCH_UTF8_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryResource {
    #[serde(flatten)]
    pub catalog: DictionaryCatalogEntry,
    pub installed: Option<InstalledDictionaryPublic>,
    pub update_available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub dictionary_id: String,
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TokenizeTextResult {
    Ok {
        tokens: Vec<srpkg_core::manifest::Token>,
    },
    MissingDictionary {
        language: String,
    },
    UnsupportedLanguage {
        language: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TokenizeTextsResult {
    Ok {
        tokens: Vec<Vec<srpkg_core::manifest::Token>>,
    },
    MissingDictionary {
        language: String,
    },
    UnsupportedLanguage {
        language: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LookupWordResult {
    Ok {
        entries: Vec<DictionaryLookupEntry>,
        source: String,
    },
    NotFound,
    MissingDictionary {
        language: String,
        kind: ResourceKind,
    },
    UnsupportedLanguage {
        language: String,
    },
}

type SharedTokenizer = Arc<dyn srpkg_lang::Tokenizer>;
type TokenizerCache = HashMap<String, (String, SharedTokenizer)>;
type LexiconCache = HashMap<String, (String, Arc<JmdictLexicon>)>;

pub struct DictionaryManager {
    root: PathBuf,
    catalog_url: String,
    client: Client,
    pool: SqlitePool,
    installs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    tokenizers: Mutex<TokenizerCache>,
    lexicons: Mutex<LexiconCache>,
    english: Mutex<Option<(String, Arc<crate::lexicon_en::EnglishLexicon>)>>,
}

impl DictionaryManager {
    pub fn new(app_data_dir: &Path, pool: SqlitePool) -> Result<Self> {
        let root = app_data_dir.join("dictionaries");
        std::fs::create_dir_all(&root)?;
        let staging = root.join(".staging");
        if staging.exists() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(15 * 60))
            .user_agent(format!("SuzuRead/{}", env!("CARGO_PKG_VERSION")))
            .build()?;
        let catalog_url = std::env::var("SUZUREAD_DICTIONARY_CATALOG_URL")
            .unwrap_or_else(|_| DEFAULT_CATALOG_URL.to_string());
        Ok(Self {
            root,
            catalog_url,
            client,
            pool,
            installs: Mutex::new(HashMap::new()),
            tokenizers: Mutex::new(HashMap::new()),
            lexicons: Mutex::new(HashMap::new()),
            english: Mutex::new(None),
        })
    }

    pub async fn list_resources(&self) -> Result<Vec<DictionaryResource>> {
        let catalog = self.load_cached_catalog().await?;
        self.merge_installed(catalog).await
    }

    pub async fn refresh_catalog(&self) -> Result<Vec<DictionaryResource>> {
        validate_remote_url(&self.catalog_url)?;
        let response = self
            .client
            .get(&self.catalog_url)
            .send()
            .await?
            .error_for_status()?;
        let bytes = response.bytes().await?;
        if bytes.len() > 1024 * 1024 {
            return Err(AppError::Other("dictionary catalog exceeds 1 MiB".into()));
        }
        let catalog: DictionaryCatalog = serde_json::from_slice(&bytes)
            .map_err(|error| AppError::Other(format!("invalid dictionary catalog: {error}")))?;
        validate_catalog(&catalog)?;
        atomic_write(&self.catalog_path(), &bytes).await?;
        self.merge_installed(catalog).await
    }

    pub async fn install(
        &self,
        app: &AppHandle,
        dictionary_id: &str,
    ) -> Result<DictionaryResource> {
        let catalog = self.load_cached_catalog().await?;
        let entry = catalog
            .resources
            .into_iter()
            .find(|entry| entry.id == dictionary_id)
            .ok_or_else(|| AppError::Other(format!("unknown dictionary `{dictionary_id}`")))?;
        validate_entry(&entry)?;

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut installs = self.installs.lock().await;
            if installs.contains_key(&entry.id) {
                return Err(AppError::Other(format!(
                    "dictionary `{}` is already installing",
                    entry.id
                )));
            }
            installs.insert(entry.id.clone(), cancel.clone());
        }

        let result = self.install_inner(app, &entry, &cancel).await;
        self.installs.lock().await.remove(&entry.id);
        result?;

        self.list_resources()
            .await?
            .into_iter()
            .find(|resource| resource.catalog.id == entry.id)
            .ok_or_else(|| AppError::Other("installed dictionary disappeared from catalog".into()))
    }

    pub async fn cancel_install(&self, dictionary_id: &str) -> bool {
        let installs = self.installs.lock().await;
        if let Some(cancel) = installs.get(dictionary_id) {
            cancel.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub async fn remove(&self, dictionary_id: &str) -> Result<()> {
        if self.installs.lock().await.contains_key(dictionary_id) {
            return Err(AppError::Other(
                "cannot remove a dictionary while it is installing".into(),
            ));
        }
        if let Some(installed) = dictionaries::find_by_id(&self.pool, dictionary_id).await? {
            self.clear_resource_cache(&installed).await;
            remove_managed_dir(&self.root, Path::new(&installed.dir_path)).await?;
            dictionaries::delete(&self.pool, dictionary_id).await?;
            self.clear_resource_cache(&installed).await;
        }
        Ok(())
    }

    pub async fn tokenize(&self, language: &str, text: &str) -> Result<TokenizeTextResult> {
        let primary = primary_subtag(language);
        if primary == "en" {
            let tokens = srpkg_lang::Tokenizer::tokenize(&srpkg_lang::en::EnglishTokenizer, text)
                .map_err(|e| AppError::Other(e.to_string()))?;
            return Ok(TokenizeTextResult::Ok { tokens });
        }
        if !srpkg_lang::registry::is_supported(&primary) {
            return Ok(TokenizeTextResult::UnsupportedLanguage { language: primary });
        }
        let Some(installed) = dictionaries::find_by_language_and_kind(
            &self.pool,
            &primary,
            ResourceKind::Tokenizer.as_str(),
        )
        .await?
        else {
            return Ok(TokenizeTextResult::MissingDictionary { language: primary });
        };
        let tokenizer = self.cached_tokenizer(&primary, &installed).await?;
        let tokens = tokenizer
            .tokenize(text)
            .map_err(|error| AppError::Other(error.to_string()))?;
        Ok(TokenizeTextResult::Ok { tokens })
    }

    pub async fn tokenize_many(
        &self,
        language: &str,
        texts: &[String],
    ) -> Result<TokenizeTextsResult> {
        if texts.len() > MAX_BATCH_TEXTS
            || texts
                .iter()
                .try_fold(0usize, |total, text| total.checked_add(text.len()))
                .is_none_or(|total| total > MAX_BATCH_UTF8_BYTES)
        {
            return Err(AppError::Other(
                "tokenize batch exceeds 256 texts or 1 MiB".into(),
            ));
        }
        let primary = primary_subtag(language);
        if primary == "en" {
            let tokens = texts
                .iter()
                .map(|text| {
                    srpkg_lang::Tokenizer::tokenize(&srpkg_lang::en::EnglishTokenizer, text)
                        .map_err(|e| AppError::Other(e.to_string()))
                })
                .collect::<Result<Vec<_>>>()?;
            return Ok(TokenizeTextsResult::Ok { tokens });
        }
        if !srpkg_lang::registry::is_supported(&primary) {
            return Ok(TokenizeTextsResult::UnsupportedLanguage { language: primary });
        }
        let Some(installed) = dictionaries::find_by_language_and_kind(
            &self.pool,
            &primary,
            ResourceKind::Tokenizer.as_str(),
        )
        .await?
        else {
            return Ok(TokenizeTextsResult::MissingDictionary { language: primary });
        };
        let tokenizer = self.cached_tokenizer(&primary, &installed).await?;
        let mut output = Vec::with_capacity(texts.len());
        for text in texts {
            output.push(
                tokenizer
                    .tokenize(text)
                    .map_err(|error| AppError::Other(error.to_string()))?,
            );
        }
        Ok(TokenizeTextsResult::Ok { tokens: output })
    }

    pub async fn lookup_word(
        &self,
        language: &str,
        preferred_gloss_language: &str,
        surface: &str,
        lemma: Option<&str>,
        phonetic: Option<&str>,
    ) -> Result<LookupWordResult> {
        let primary = primary_subtag(language);
        if surface.chars().count() > 200
            || lemma.is_some_and(|l| l.chars().count() > 200)
            || phonetic.is_some_and(|p| p.chars().count() > 200)
        {
            return Err(AppError::Other("查询内容不能超过 200 字".into()));
        }
        if surface.trim().is_empty() {
            return Ok(LookupWordResult::NotFound);
        }
        if primary == "en" {
            return self
                .lookup_english(preferred_gloss_language, surface, lemma)
                .await;
        }
        if primary != "ja" {
            return Ok(LookupWordResult::UnsupportedLanguage { language: primary });
        }
        let Some(installed) = dictionaries::find_by_language_and_kind(
            &self.pool,
            &primary,
            ResourceKind::Lexicon.as_str(),
        )
        .await?
        else {
            return Ok(LookupWordResult::MissingDictionary {
                language: primary,
                kind: ResourceKind::Lexicon,
            });
        };
        let lexicon = self.cached_lexicon(&primary, &installed).await?;
        let entries = lexicon
            .lookup(preferred_gloss_language, surface, lemma, phonetic)
            .await?;
        if entries.is_empty() {
            Ok(LookupWordResult::NotFound)
        } else {
            Ok(LookupWordResult::Ok {
                entries,
                source: "JMdict".into(),
            })
        }
    }

    async fn cached_tokenizer(
        &self,
        language: &str,
        installed: &InstalledDictionary,
    ) -> Result<SharedTokenizer> {
        let cache_key = format!("{}:{}", installed.dictionary_id, installed.version);
        let mut cache = self.tokenizers.lock().await;
        if let Some((key, tokenizer)) = cache.get(language) {
            if key == &cache_key {
                return Ok(tokenizer.clone());
            }
        }
        let tokenizer = load_installed_tokenizer(installed)?;
        cache.insert(language.to_string(), (cache_key, tokenizer.clone()));
        Ok(tokenizer)
    }

    async fn cached_lexicon(
        &self,
        language: &str,
        installed: &InstalledDictionary,
    ) -> Result<Arc<JmdictLexicon>> {
        if installed.engine != "jmdict-sqlite" {
            return Err(AppError::Other(format!(
                "unsupported lexicon engine `{}`",
                installed.engine
            )));
        }
        let cache_key = format!("{}:{}", installed.dictionary_id, installed.version);
        {
            let cache = self.lexicons.lock().await;
            if let Some((key, lexicon)) = cache.get(language) {
                if key == &cache_key {
                    return Ok(lexicon.clone());
                }
            }
        }
        let lexicon = Arc::new(JmdictLexicon::open(Path::new(&installed.dir_path)).await?);
        self.lexicons
            .lock()
            .await
            .insert(language.to_string(), (cache_key, lexicon.clone()));
        Ok(lexicon)
    }

    async fn clear_resource_cache(&self, installed: &InstalledDictionary) {
        match installed.resource_kind.as_str() {
            "lexicon" => {
                self.lexicons.lock().await.remove(&installed.language);
                if installed.language == "en" {
                    self.english.lock().await.take();
                }
            }
            _ => {
                self.tokenizers.lock().await.remove(&installed.language);
            }
        }
    }

    async fn install_inner(
        &self,
        app: &AppHandle,
        entry: &DictionaryCatalogEntry,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let job_id = Uuid::new_v4().to_string();
        let job_root = self.root.join(".staging").join(&job_id);
        let archive_path = job_root.join("dictionary.zip");
        let extracted_path = job_root.join("extracted");
        tokio::fs::create_dir_all(&job_root).await?;

        let result = async {
            emit_progress(app, entry, "downloading", 0)?;
            let digest = self
                .download_archive(app, entry, cancel, &archive_path)
                .await?;
            if digest != entry.archive_sha256.to_ascii_lowercase() {
                return Err(AppError::Other(format!(
                    "dictionary checksum mismatch: expected {}, got {digest}",
                    entry.archive_sha256
                )));
            }
            check_cancelled(cancel)?;
            emit_progress(app, entry, "verifying", entry.archive_bytes)?;

            let archive_path_clone = archive_path.clone();
            let extracted_path_clone = extracted_path.clone();
            let installed_limit = entry.installed_bytes.min(MAX_EXTRACTED_BYTES);
            let resource_kind = entry.kind;
            let english = entry.engine == "ecdict-sqlite";
            tauri::async_runtime::spawn_blocking(move || {
                if english {
                    archive::extract_english_archive(
                        &archive_path_clone,
                        &extracted_path_clone,
                        installed_limit,
                    )
                } else {
                    extract_dictionary_archive(
                        &archive_path_clone,
                        &extracted_path_clone,
                        installed_limit,
                        resource_kind,
                    )
                }
            })
            .await
            .map_err(|error| {
                AppError::Other(format!("dictionary extraction task failed: {error}"))
            })??;

            check_cancelled(cancel)?;
            match entry.kind {
                ResourceKind::Tokenizer => {
                    let tokenizer = srpkg_lang::registry::load(&entry.language, &extracted_path)
                        .map_err(|error| {
                            AppError::Other(format!("dictionary validation failed: {error}"))
                        })?
                        .ok_or_else(|| {
                            AppError::Other(format!("unsupported language `{}`", entry.language))
                        })?;
                    tokenizer.tokenize("テスト").map_err(|error| {
                        AppError::Other(format!("dictionary smoke test failed: {error}"))
                    })?;
                }
                ResourceKind::Lexicon => {
                    if entry.engine == "ecdict-sqlite" {
                        let english =
                            crate::lexicon_en::EnglishLexicon::open(&extracted_path).await?;
                        if english.lookup("zh", "hello", None).await?.is_empty() {
                            return Err(AppError::Other("英语词典缺少基础词条".into()));
                        }
                        english.close().await;
                    } else {
                        let lexicon =
                            JmdictLexicon::open(&extracted_path)
                                .await
                                .map_err(|error| {
                                    AppError::Other(format!("lexicon validation failed: {error}"))
                                })?;
                        let entries = lexicon
                            .lookup("eng", "日本語", Some("日本語"), Some("にほんご"))
                            .await?;
                        if entries.is_empty() {
                            return Err(AppError::Other(
                                "lexicon smoke test returned no entry for 日本語".into(),
                            ));
                        }
                    }
                }
            }

            emit_progress(app, entry, "installing", entry.archive_bytes)?;
            self.activate_install(entry, &extracted_path).await?;
            match entry.kind {
                ResourceKind::Tokenizer => {
                    self.tokenizers.lock().await.remove(&entry.language);
                }
                ResourceKind::Lexicon => {
                    self.lexicons.lock().await.remove(&entry.language);
                    if entry.language == "en" {
                        self.english.lock().await.take();
                    }
                }
            }
            emit_progress(app, entry, "complete", entry.archive_bytes)?;
            Ok(())
        }
        .await;

        let _ = tokio::fs::remove_dir_all(&job_root).await;
        result
    }

    async fn download_archive(
        &self,
        app: &AppHandle,
        entry: &DictionaryCatalogEntry,
        cancel: &AtomicBool,
        path: &Path,
    ) -> Result<String> {
        validate_remote_url(&entry.archive_url)?;
        let response = self
            .client
            .get(&entry.archive_url)
            .send()
            .await?
            .error_for_status()?;
        if response
            .content_length()
            .is_some_and(|length| length > entry.archive_bytes)
        {
            return Err(AppError::Other(
                "dictionary response exceeds catalog size".into(),
            ));
        }
        let mut stream = response.bytes_stream();
        let mut file = tokio::fs::File::create(path).await?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0u64;
        while let Some(chunk) = stream.next().await {
            check_cancelled(cancel)?;
            let chunk = chunk?;
            downloaded = downloaded
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| AppError::Other("dictionary download size overflow".into()))?;
            if downloaded > entry.archive_bytes || downloaded > MAX_ARCHIVE_BYTES {
                return Err(AppError::Other(
                    "dictionary download exceeds size limit".into(),
                ));
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            emit_progress(app, entry, "downloading", downloaded)?;
        }
        file.flush().await?;
        if downloaded != entry.archive_bytes {
            return Err(AppError::Other(format!(
                "dictionary size mismatch: expected {}, got {downloaded}",
                entry.archive_bytes
            )));
        }
        Ok(format!("{:x}", hasher.finalize()))
    }

    async fn activate_install(
        &self,
        entry: &DictionaryCatalogEntry,
        extracted_path: &Path,
    ) -> Result<()> {
        let previous = dictionaries::find_by_id(&self.pool, &entry.id).await?;
        let parent = self.root.join(&entry.id);
        let target = parent.join(&entry.version);
        tokio::fs::create_dir_all(&parent).await?;
        let backup = parent.join(format!(".backup-{}", Uuid::new_v4()));
        let target_existed = tokio::fs::try_exists(&target).await?;
        if target_existed {
            tokio::fs::rename(&target, &backup).await?;
        }
        if let Err(error) = tokio::fs::rename(extracted_path, &target).await {
            if target_existed {
                let _ = tokio::fs::rename(&backup, &target).await;
            }
            return Err(error.into());
        }

        let installed = InstalledDictionary {
            dictionary_id: entry.id.clone(),
            resource_kind: entry.kind.as_str().to_string(),
            language: entry.language.clone(),
            engine: entry.engine.clone(),
            version: entry.version.clone(),
            dir_path: target.to_string_lossy().into_owned(),
            sha256: entry.archive_sha256.clone(),
            size_bytes: i64::try_from(entry.installed_bytes)
                .map_err(|_| AppError::Other("installed size exceeds i64".into()))?,
            installed_at: String::new(),
        };
        if let Err(error) = dictionaries::upsert(&self.pool, &installed).await {
            let _ = tokio::fs::remove_dir_all(&target).await;
            if target_existed {
                let _ = tokio::fs::rename(&backup, &target).await;
            }
            return Err(error);
        }
        if target_existed {
            let _ = tokio::fs::remove_dir_all(&backup).await;
        }
        if let Some(previous) = previous {
            let previous_path = PathBuf::from(previous.dir_path);
            if previous_path != target {
                let _ = remove_managed_dir(&self.root, &previous_path).await;
            }
        }
        Ok(())
    }

    async fn load_cached_catalog(&self) -> Result<DictionaryCatalog> {
        let path = self.catalog_path();
        if !tokio::fs::try_exists(&path).await? {
            return Ok(DictionaryCatalog {
                schema_version: CATALOG_SCHEMA,
                resources: Vec::new(),
            });
        }
        let bytes = tokio::fs::read(path).await?;
        let catalog: DictionaryCatalog = serde_json::from_slice(&bytes)
            .map_err(|error| AppError::Other(format!("invalid cached catalog: {error}")))?;
        validate_catalog(&catalog)?;
        Ok(catalog)
    }

    async fn merge_installed(&self, catalog: DictionaryCatalog) -> Result<Vec<DictionaryResource>> {
        let installed = dictionaries::list(&self.pool)
            .await?
            .into_iter()
            .map(|value| (value.dictionary_id.clone(), value))
            .collect::<HashMap<_, _>>();
        let mut resources: Vec<DictionaryResource> = catalog
            .resources
            .into_iter()
            .map(|catalog| {
                let current = installed.get(&catalog.id);
                DictionaryResource {
                    update_available: current.is_some_and(|value| value.version != catalog.version),
                    installed: current.map(InstalledDictionaryPublic::from),
                    catalog,
                }
            })
            .collect();
        for current in installed.values() {
            if resources
                .iter()
                .any(|r| r.catalog.id == current.dictionary_id)
            {
                continue;
            }
            let local = Path::new(&current.dir_path).join("RESOURCE.json");
            if tokio::fs::try_exists(&local).await? {
                let catalog: DictionaryCatalogEntry =
                    serde_json::from_slice(&tokio::fs::read(local).await?)?;
                validate_entry(&catalog)?;
                resources.push(DictionaryResource {
                    catalog,
                    installed: Some(InstalledDictionaryPublic::from(current)),
                    update_available: false,
                });
            }
        }
        Ok(resources)
    }

    fn catalog_path(&self) -> PathBuf {
        self.root.join("catalog-v1.json")
    }
}

fn load_installed_tokenizer(installed: &InstalledDictionary) -> Result<SharedTokenizer> {
    if installed.engine != "lindera-ipadic" {
        return Err(AppError::Other(format!(
            "unsupported dictionary engine `{}`",
            installed.engine
        )));
    }
    srpkg_lang::registry::load(&installed.language, Path::new(&installed.dir_path))
        .map_err(|error| AppError::Other(error.to_string()))?
        .ok_or_else(|| AppError::Other(format!("unsupported language `{}`", installed.language)))
}

fn emit_progress(
    app: &AppHandle,
    entry: &DictionaryCatalogEntry,
    phase: &str,
    downloaded_bytes: u64,
) -> Result<()> {
    app.emit(
        PROGRESS_EVENT,
        InstallProgress {
            dictionary_id: entry.id.clone(),
            phase: phase.to_string(),
            downloaded_bytes,
            total_bytes: entry.archive_bytes,
        },
    )?;
    Ok(())
}

fn check_cancelled(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(AppError::Other("dictionary installation cancelled".into()))
    } else {
        Ok(())
    }
}

fn primary_subtag(language: &str) -> String {
    language
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

async fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = path.with_extension("tmp");
    let backup = path.with_extension("bak");
    tokio::fs::write(&tmp, bytes).await?;
    let existed = tokio::fs::try_exists(path).await?;
    if existed {
        if tokio::fs::try_exists(&backup).await? {
            tokio::fs::remove_file(&backup).await?;
        }
        tokio::fs::rename(path, &backup).await?;
    }
    if let Err(error) = tokio::fs::rename(&tmp, path).await {
        if existed {
            let _ = tokio::fs::rename(&backup, path).await;
        }
        return Err(error.into());
    }
    if existed {
        let _ = tokio::fs::remove_file(backup).await;
    }
    Ok(())
}

async fn remove_managed_dir(root: &Path, path: &Path) -> Result<()> {
    if !tokio::fs::try_exists(path).await? {
        return Ok(());
    }
    let root = tokio::fs::canonicalize(root).await?;
    let path = tokio::fs::canonicalize(path).await?;
    if path == root || !path.starts_with(&root) {
        return Err(AppError::Other(
            "refusing to remove unmanaged dictionary path".into(),
        ));
    }
    tokio::fs::remove_dir_all(path).await?;
    Ok(())
}
