use super::*;
use crate::lexicon_en::EnglishLexicon;
use serde::Deserialize;
use tokio::io::AsyncReadExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCapability {
    pub language: String,
    pub name: String,
    pub tokenizer: Capability,
    pub lexicon: Capability,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub status: &'static str,
    pub name: String,
    pub resource_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalSource {
    schema_version: u32,
    engine: String,
    language: String,
    version: String,
    source_url: String,
    source_sha256: String,
    license_name: String,
    license_url: String,
}

impl DictionaryManager {
    pub async fn capabilities(&self) -> Result<Vec<LanguageCapability>> {
        let installed = dictionaries::list(&self.pool).await?;
        let status = |language: &str, kind: &str| {
            if installed
                .iter()
                .any(|d| d.language == language && d.resource_kind == kind)
            {
                "ready"
            } else {
                "missing"
            }
        };
        Ok(vec![
            LanguageCapability {
                language: "ja".into(),
                name: "日语".into(),
                tokenizer: Capability {
                    status: status("ja", "tokenizer"),
                    name: "IPADIC 日语分词".into(),
                    resource_id: Some("ja-ipadic".into()),
                },
                lexicon: Capability {
                    status: status("ja", "lexicon"),
                    name: "JMdict".into(),
                    resource_id: Some("ja-jmdict".into()),
                },
            },
            LanguageCapability {
                language: "en".into(),
                name: "英语".into(),
                tokenizer: Capability {
                    status: "ready",
                    name: "内置英语词边界".into(),
                    resource_id: None,
                },
                lexicon: Capability {
                    status: status("en", "lexicon"),
                    name: "ECDICT 英汉词典".into(),
                    resource_id: Some("en-ecdict".into()),
                },
            },
        ])
    }
    pub(super) async fn lookup_english(
        &self,
        preferred: &str,
        surface: &str,
        lemma: Option<&str>,
    ) -> Result<LookupWordResult> {
        let Some(installed) =
            dictionaries::find_by_language_and_kind(&self.pool, "en", "lexicon").await?
        else {
            return Ok(LookupWordResult::MissingDictionary {
                language: "en".into(),
                kind: ResourceKind::Lexicon,
            });
        };
        if installed.engine != "ecdict-sqlite" {
            return Err(AppError::Other("未支持的英语词典引擎".into()));
        }
        let key = format!("{}:{}", installed.dictionary_id, installed.version);
        let mut cache = self.english.lock().await;
        let lexicon = match &*cache {
            Some((current, lexicon)) if current == &key => lexicon.clone(),
            _ => {
                let lexicon = Arc::new(EnglishLexicon::open(Path::new(&installed.dir_path)).await?);
                *cache = Some((key, lexicon.clone()));
                lexicon
            }
        };
        drop(cache);
        let entries = lexicon.lookup(preferred, surface, lemma).await?;
        if entries.is_empty() {
            Ok(LookupWordResult::NotFound)
        } else {
            Ok(LookupWordResult::Ok {
                entries,
                source: "ECDICT".into(),
            })
        }
    }
    /// Local package installation uses the same managed directories, validation and activation.
    pub async fn install_local_english(
        &self,
        app: &AppHandle,
        path: &Path,
    ) -> Result<DictionaryResource> {
        self.install_local_with_progress(path, |entry, phase, size| {
            emit_progress(app, entry, phase, size)
        })
        .await
    }
    async fn install_local_with_progress(
        &self,
        path: &Path,
        progress: impl Fn(&DictionaryCatalogEntry, &str, u64) -> Result<()>,
    ) -> Result<DictionaryResource> {
        let id = "en-ecdict";
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut installs = self.installs.lock().await;
            if installs.contains_key(id) {
                return Err(AppError::Other("英语词典正在安装".into()));
            }
            installs.insert(id.into(), cancel.clone());
        }
        let root = self.root.join(".staging").join(Uuid::new_v4().to_string());
        let result = async {
            let archive_size = tokio::fs::metadata(path).await?.len();
            if archive_size == 0 || archive_size > MAX_ARCHIVE_BYTES {
                return Err(AppError::Other("词典包大小无效".into()));
            }
            tokio::fs::create_dir_all(&root).await?;
            let archive = root.join("dictionary.zip");
            let mut bytes = Vec::new();
            tokio::fs::File::open(path)
                .await?
                .take(MAX_ARCHIVE_BYTES + 1)
                .read_to_end(&mut bytes)
                .await?;
            if bytes.len() as u64 > MAX_ARCHIVE_BYTES {
                return Err(AppError::Other("词典包超过大小限制".into()));
            }
            let archive_size = bytes.len() as u64;
            let digest = srpkg_core::sha256_hex(&bytes);
            tokio::fs::write(&archive, &bytes).await?;
            drop(bytes);
            let extracted = root.join("extracted");
            let (input, output) = (archive.clone(), extracted.clone());
            tauri::async_runtime::spawn_blocking(move || {
                archive::extract_english_archive(&input, &output, MAX_EXTRACTED_BYTES)
            })
            .await
            .map_err(|e| AppError::Other(e.to_string()))??;
            let source: LocalSource =
                serde_json::from_slice(&tokio::fs::read(extracted.join("SOURCE.json")).await?)?;
            if source.schema_version != 1
                || source.engine != "ecdict-sqlite"
                || source.language != "en"
                || source.source_sha256.len() != 64
                || !source.source_sha256.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err(AppError::Other("不是有效的 ECDICT 词典资源包".into()));
            }
            validate_remote_url(&source.source_url)?;
            let mut installed_bytes = 0;
            for name in ["ecdict.sqlite3", "LICENSE.txt", "SOURCE.json"] {
                installed_bytes += tokio::fs::metadata(extracted.join(name)).await?.len();
            }
            let entry = DictionaryCatalogEntry {
                id: id.into(),
                kind: ResourceKind::Lexicon,
                language: "en".into(),
                display_name: "ECDICT 英汉词典（本地资源）".into(),
                engine: source.engine,
                version: source.version,
                archive_url: source.source_url,
                archive_sha256: digest,
                archive_bytes: archive_size,
                installed_bytes,
                license_name: source.license_name,
                license_url: source.license_url,
            };
            validate_entry(&entry)?;
            progress(&entry, "verifying", archive_size)?;
            let lexicon = EnglishLexicon::open(&extracted).await?;
            if lexicon.lookup("zh", "hello", None).await?.is_empty() {
                return Err(AppError::Other("英语词典缺少基础词条".into()));
            }
            lexicon.close().await;
            check_cancelled(&cancel)?;
            tokio::fs::write(extracted.join("RESOURCE.json"), serde_json::to_vec(&entry)?).await?;
            self.english.lock().await.take();
            progress(&entry, "installing", archive_size)?;
            self.activate_install(&entry, &extracted).await?;
            // Delivery failure after commit must not report a failed installation.
            let _ = progress(&entry, "complete", archive_size);
            let installed = dictionaries::find_by_id(&self.pool, id)
                .await?
                .map(|i| InstalledDictionaryPublic::from(&i));
            Ok(DictionaryResource {
                catalog: entry,
                installed,
                update_available: false,
            })
        }
        .await;
        self.installs.lock().await.remove(id);
        let _ = tokio::fs::remove_dir_all(&root).await;
        result
    }
}

#[cfg(test)]
mod tests;
