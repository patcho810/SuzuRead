use std::collections::HashSet;

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

pub(super) const CATALOG_SCHEMA: u32 = 1;
pub(super) const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
pub(super) const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    #[default]
    Tokenizer,
    Lexicon,
}

impl ResourceKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Tokenizer => "tokenizer",
            Self::Lexicon => "lexicon",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DictionaryCatalog {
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

pub(super) fn validate_catalog(catalog: &DictionaryCatalog) -> Result<()> {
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

pub(super) fn validate_entry(entry: &DictionaryCatalogEntry) -> Result<()> {
    if !is_safe_component(&entry.id) || !is_safe_component(&entry.version) {
        return Err(AppError::Other(
            "dictionary id/version contains unsafe characters".into(),
        ));
    }
    let supported = matches!(
        (entry.kind, entry.engine.as_str(), entry.language.as_str()),
        (ResourceKind::Tokenizer, "lindera-ipadic", "ja")
            | (ResourceKind::Lexicon, "jmdict-sqlite", "ja")
            | (ResourceKind::Lexicon, "ecdict-sqlite", "en")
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

pub(super) fn validate_remote_url(value: &str) -> Result<()> {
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

fn is_safe_component(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && value != "."
        && value != ".."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> DictionaryCatalogEntry {
        DictionaryCatalogEntry {
            id: "ja-ipadic".into(),
            kind: ResourceKind::Tokenizer,
            language: "ja".into(),
            display_name: "日本語 IPAdic".into(),
            engine: "lindera-ipadic".into(),
            version: "2.7.0-20070801.1".into(),
            archive_url: "https://github.com/patcho810/SuzuRead-Resources/releases/download/dictionary-ja-ipadic-1/ja-ipadic.zip".into(),
            archive_sha256: "a".repeat(64),
            archive_bytes: 1024,
            installed_bytes: 2048,
            license_name: "IPAdic License".into(),
            license_url: "https://github.com/patcho810/SuzuRead-Resources/releases/download/dictionary-ja-ipadic-1/LICENSE.txt".into(),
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
}
