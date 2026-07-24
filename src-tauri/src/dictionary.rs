use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use uuid::Uuid;
use zip::ZipArchive;

use crate::{
    db::dictionaries::{self, InstalledDictionary, InstalledDictionaryPublic},
    error::{AppError, Result},
    lexicon::{DictionaryLookupEntry, JmdictLexicon},
};

const CATALOG_SCHEMA: u32 = 1;
const DEFAULT_CATALOG_URL: &str =
    "https://github.com/patcho810/SuzuRead/releases/download/dictionary-catalog-v1/catalog.json";
const PROGRESS_EVENT: &str = "dictionary-install-progress";
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
const TOKENIZER_REQUIRED_FILES: [&str; 8] = [
    "char_def.bin",
    "dict.da",
    "dict.vals",
    "dict.words",
    "dict.wordsidx",
    "matrix.mtx",
    "unk.bin",
    "LICENSE.txt",
];
const LEXICON_REQUIRED_FILES: [&str; 3] = ["jmdict.sqlite3", "LICENSE.txt", "SOURCE.json"];
const MAX_BATCH_TEXTS: usize = 256;
const MAX_BATCH_UTF8_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    #[default]
    Tokenizer,
    Lexicon,
}

impl ResourceKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Tokenizer => "tokenizer",
            Self::Lexicon => "lexicon",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryCatalog {
    pub schema_version: u32,
    pub resources: Vec<DictionaryCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryCatalogEntry {
    pub id: String,
    #[serde(default)]
    pub kind: ResourceKind,
    pub language: String,
    pub display_name: String,
    pub engine: String,
    pub version: String,
    pub archive_url: String,
    pub archive_sha256: String,
    pub archive_bytes: u64,
    pub installed_bytes: u64,
    pub license_name: String,
    pub license_url: String,
}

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
            if installs.insert(entry.id.clone(), cancel.clone()).is_some() {
                return Err(AppError::Other(format!(
                    "dictionary `{}` is already installing",
                    entry.id
                )));
            }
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
            remove_managed_dir(&self.root, Path::new(&installed.dir_path)).await?;
            dictionaries::delete(&self.pool, dictionary_id).await?;
            self.clear_resource_cache(&installed).await;
        }
        Ok(())
    }

    pub async fn tokenize(&self, language: &str, text: &str) -> Result<TokenizeTextResult> {
        let primary = primary_subtag(language);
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
        let cache_key = format!("{}:{}", installed.dictionary_id, installed.version);
        let tokenizer = {
            let mut cache = self.tokenizers.lock().await;
            if let Some((key, tokenizer)) = cache.get(&primary) {
                if key == &cache_key {
                    tokenizer.clone()
                } else {
                    let tokenizer = load_installed_tokenizer(&installed)?;
                    cache.insert(primary.clone(), (cache_key, tokenizer.clone()));
                    tokenizer
                }
            } else {
                let tokenizer = load_installed_tokenizer(&installed)?;
                cache.insert(primary.clone(), (cache_key, tokenizer.clone()));
                tokenizer
            }
        };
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
            Ok(LookupWordResult::Ok { entries })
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
            tauri::async_runtime::spawn_blocking(move || {
                extract_dictionary_archive(
                    &archive_path_clone,
                    &extracted_path_clone,
                    installed_limit,
                    resource_kind,
                )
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
                    let lexicon = JmdictLexicon::open(&extracted_path)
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

            emit_progress(app, entry, "installing", entry.archive_bytes)?;
            self.activate_install(entry, &extracted_path).await?;
            match entry.kind {
                ResourceKind::Tokenizer => {
                    self.tokenizers.lock().await.remove(&entry.language);
                }
                ResourceKind::Lexicon => {
                    self.lexicons.lock().await.remove(&entry.language);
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

        let previous = dictionaries::find_by_id(&self.pool, &entry.id).await?;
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
        Ok(catalog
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
            .collect())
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

fn validate_catalog(catalog: &DictionaryCatalog) -> Result<()> {
    if catalog.schema_version != CATALOG_SCHEMA {
        return Err(AppError::Other(format!(
            "unsupported dictionary catalog schema {}",
            catalog.schema_version
        )));
    }
    let mut ids = HashSet::new();
    let mut language_kinds = HashSet::new();
    for entry in &catalog.resources {
        validate_entry(entry)?;
        if !ids.insert(entry.id.as_str()) {
            return Err(AppError::Other(format!(
                "duplicate dictionary id `{}`",
                entry.id
            )));
        }
        if !language_kinds.insert((entry.language.as_str(), entry.kind)) {
            return Err(AppError::Other(format!(
                "duplicate {:?} resource for language `{}`",
                entry.kind, entry.language
            )));
        }
    }
    Ok(())
}

fn validate_entry(entry: &DictionaryCatalogEntry) -> Result<()> {
    if !is_safe_component(&entry.id) || !is_safe_component(&entry.version) {
        return Err(AppError::Other(
            "dictionary id/version contains unsafe characters".into(),
        ));
    }
    let supported = matches!(
        (entry.kind, entry.engine.as_str(), entry.language.as_str()),
        (ResourceKind::Tokenizer, "lindera-ipadic", "ja")
            | (ResourceKind::Lexicon, "jmdict-sqlite", "ja")
    );
    if !supported {
        return Err(AppError::Other(format!(
            "unsupported dictionary resource `{}`",
            entry.id
        )));
    }
    if entry.archive_bytes == 0
        || entry.archive_bytes > MAX_ARCHIVE_BYTES
        || entry.installed_bytes == 0
        || entry.installed_bytes > MAX_EXTRACTED_BYTES
    {
        return Err(AppError::Other(
            "dictionary size is outside allowed limits".into(),
        ));
    }
    if entry.archive_sha256.len() != 64
        || !entry
            .archive_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(AppError::Other("dictionary SHA-256 is invalid".into()));
    }
    validate_remote_url(&entry.archive_url)?;
    validate_remote_url(&entry.license_url)?;
    Ok(())
}

fn validate_remote_url(value: &str) -> Result<()> {
    let url = Url::parse(value)
        .map_err(|error| AppError::Other(format!("invalid dictionary URL: {error}")))?;
    if url.scheme() != "https" {
        return Err(AppError::Other("dictionary URL must use HTTPS".into()));
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host != "github.com" && !host.ends_with(".githubusercontent.com") {
        return Err(AppError::Other(format!(
            "dictionary URL host `{host}` is not allowed"
        )));
    }
    Ok(())
}

fn extract_dictionary_archive(
    archive_path: &Path,
    output_dir: &Path,
    limit: u64,
    kind: ResourceKind,
) -> Result<()> {
    std::fs::create_dir_all(output_dir)?;
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    let required: &[&str] = match kind {
        ResourceKind::Tokenizer => &TOKENIZER_REQUIRED_FILES,
        ResourceKind::Lexicon => &LEXICON_REQUIRED_FILES,
    };
    let allowed = required.iter().copied().collect::<HashSet<_>>();
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if !allowed.contains(name.as_str()) || entry.is_dir() {
            return Err(AppError::Other(format!(
                "unexpected dictionary archive entry `{name}`"
            )));
        }
        if !seen.insert(name.clone()) {
            return Err(AppError::Other(format!(
                "duplicate dictionary archive entry `{name}`"
            )));
        }
        let mut output = File::create(output_dir.join(&name))?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            total = total
                .checked_add(read as u64)
                .ok_or_else(|| AppError::Other("dictionary extracted size overflow".into()))?;
            if total > limit || total > MAX_EXTRACTED_BYTES {
                return Err(AppError::Other(
                    "dictionary archive exceeds extracted size limit".into(),
                ));
            }
            output.write_all(&buffer[..read])?;
        }
    }
    for required_file in required {
        if !seen.contains(*required_file) {
            return Err(AppError::Other(format!(
                "dictionary archive is missing `{required_file}`"
            )));
        }
    }
    Ok(())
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

fn is_safe_component(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && value != "."
        && value != ".."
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

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{write::SimpleFileOptions, ZipWriter};

    fn entry() -> DictionaryCatalogEntry {
        DictionaryCatalogEntry {
            id: "ja-ipadic".into(),
            kind: ResourceKind::Tokenizer,
            language: "ja".into(),
            display_name: "日本語 IPAdic".into(),
            engine: "lindera-ipadic".into(),
            version: "2.7.0-20070801.1".into(),
            archive_url: "https://github.com/patcho810/SuzuRead/releases/download/dictionary-ja-ipadic-1/ja-ipadic.zip".into(),
            archive_sha256: "a".repeat(64),
            archive_bytes: 1024,
            installed_bytes: 2048,
            license_name: "IPAdic License".into(),
            license_url: "https://github.com/patcho810/SuzuRead/releases/download/dictionary-ja-ipadic-1/LICENSE.txt".into(),
        }
    }

    #[test]
    fn validates_catalog_and_rejects_duplicates() {
        let value = entry();
        validate_catalog(&DictionaryCatalog {
            schema_version: 1,
            resources: vec![value.clone()],
        })
        .unwrap();
        assert!(validate_catalog(&DictionaryCatalog {
            schema_version: 1,
            resources: vec![value.clone(), value],
        })
        .is_err());

        let mut lexicon = entry();
        lexicon.id = "ja-jmdict".into();
        lexicon.kind = ResourceKind::Lexicon;
        lexicon.engine = "jmdict-sqlite".into();
        validate_catalog(&DictionaryCatalog {
            schema_version: 1,
            resources: vec![entry(), lexicon],
        })
        .unwrap();

        let mut second_tokenizer = entry();
        second_tokenizer.id = "ja-ipadic-alt".into();
        assert!(validate_catalog(&DictionaryCatalog {
            schema_version: 1,
            resources: vec![entry(), second_tokenizer],
        })
        .is_err());
    }

    #[test]
    fn rejects_insecure_or_unsafe_entries() {
        let mut value = entry();
        value.archive_url = "http://github.com/file.zip".into();
        assert!(validate_entry(&value).is_err());
        let mut value = entry();
        value.id = "../escape".into();
        assert!(validate_entry(&value).is_err());
        let mut value = entry();
        value.archive_sha256 = "not-a-hash".into();
        assert!(validate_entry(&value).is_err());
    }

    #[test]
    fn extracts_only_complete_whitelisted_archives() {
        let root =
            std::env::temp_dir().join(format!("suzuread-dictionary-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("valid.zip");
        write_test_archive(&archive, TOKENIZER_REQUIRED_FILES.as_slice(), 8);
        let output = root.join("out");
        extract_dictionary_archive(&archive, &output, 1024, ResourceKind::Tokenizer).unwrap();
        for name in TOKENIZER_REQUIRED_FILES {
            assert!(output.join(name).is_file());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_missing_unexpected_and_oversized_archive_entries() {
        let root =
            std::env::temp_dir().join(format!("suzuread-dictionary-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();

        let missing = root.join("missing.zip");
        write_test_archive(&missing, &TOKENIZER_REQUIRED_FILES[..6], 8);
        assert!(extract_dictionary_archive(
            &missing,
            &root.join("missing-out"),
            1024,
            ResourceKind::Tokenizer,
        )
        .is_err());

        let mut names = TOKENIZER_REQUIRED_FILES.to_vec();
        names.push("../escape");
        let unexpected = root.join("unexpected.zip");
        write_test_archive(&unexpected, &names, 8);
        assert!(extract_dictionary_archive(
            &unexpected,
            &root.join("unexpected-out"),
            1024,
            ResourceKind::Tokenizer,
        )
        .is_err());

        let oversized = root.join("oversized.zip");
        write_test_archive(&oversized, TOKENIZER_REQUIRED_FILES.as_slice(), 64);
        assert!(extract_dictionary_archive(
            &oversized,
            &root.join("oversized-out"),
            100,
            ResourceKind::Tokenizer,
        )
        .is_err());

        std::fs::remove_dir_all(root).unwrap();
    }

    fn write_test_archive(path: &Path, names: &[&str], bytes_per_file: usize) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for name in names {
            writer.start_file(name, options).unwrap();
            writer.write_all(&vec![7; bytes_per_file]).unwrap();
        }
        writer.finish().unwrap();
    }
}
