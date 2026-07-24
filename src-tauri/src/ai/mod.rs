//! OpenAI-compatible AI 配置与连接测试。
//!
//! 非敏感配置存 SQLite，API Key 存系统 keyring；前端只拿到 `hasApiKey`。

mod openai_compatible;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    db::settings::{self, StoredAiSettings},
    error::{AppError, Result},
};

const KEYRING_SERVICE: &str = "com.tauri-app.suzuread";
const KEYRING_ACCOUNT: &str = "openai-compatible-api-key";

pub struct AiService {
    client: reqwest::Client,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsInput {
    pub base_url: String,
    pub model: String,
    pub no_auth: bool,
    /// `None` / 空白表示沿用 keyring 中的现有 Key；明文只会从前端流向 Rust。
    #[serde(default)]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsView {
    pub base_url: String,
    pub model: String,
    pub no_auth: bool,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConnectionTestResult {
    pub ok: bool,
    pub message: String,
    pub latency_ms: u64,
    pub http_status: Option<u16>,
    pub model: Option<String>,
}

impl AiService {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("SuzuRead/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { client })
    }

    pub async fn get_settings(&self, pool: &SqlitePool) -> Result<AiSettingsView> {
        let stored = settings::load_ai_settings(pool).await?.unwrap_or_default();
        let configured = !stored.base_url.is_empty() && !stored.model.is_empty();
        let has_api_key = if stored.no_auth || !configured {
            false
        } else {
            read_api_key().await?.is_some()
        };
        Ok(AiSettingsView::from_stored(stored, has_api_key))
    }

    pub async fn save_settings(
        &self,
        pool: &SqlitePool,
        input: AiSettingsInput,
    ) -> Result<AiSettingsView> {
        let (stored, submitted_key) = normalize_input(input)?;

        let has_api_key = if stored.no_auth {
            delete_api_key().await?;
            false
        } else if let Some(api_key) = submitted_key {
            set_api_key(api_key).await?;
            true
        } else {
            read_api_key().await?.is_some()
        };

        if !stored.no_auth && !has_api_key {
            return Err(AppError::Other(
                "API Key 尚未保存；请输入 Key，或启用“无需鉴权”".into(),
            ));
        }

        settings::save_ai_settings(pool, &stored).await?;
        Ok(AiSettingsView::from_stored(stored, has_api_key))
    }

    pub async fn test_connection(&self, input: AiSettingsInput) -> Result<AiConnectionTestResult> {
        let (stored, submitted_key) = normalize_input(input)?;
        let api_key = if stored.no_auth {
            None
        } else if let Some(api_key) = submitted_key {
            Some(api_key)
        } else {
            read_api_key().await?
        };

        if !stored.no_auth && api_key.is_none() {
            return Err(AppError::Other(
                "没有可用于测试的 API Key；请输入 Key，或启用“无需鉴权”".into(),
            ));
        }

        openai_compatible::test_connection(&self.client, &stored, api_key.as_deref()).await
    }
}

impl AiSettingsView {
    fn from_stored(stored: StoredAiSettings, has_api_key: bool) -> Self {
        Self {
            base_url: stored.base_url,
            model: stored.model,
            no_auth: stored.no_auth,
            has_api_key,
        }
    }
}

fn normalize_input(input: AiSettingsInput) -> Result<(StoredAiSettings, Option<String>)> {
    let base_url = input.base_url.trim().trim_end_matches('/').to_owned();
    let model = input.model.trim().to_owned();
    if base_url.is_empty() {
        return Err(AppError::Other("Base URL 不能为空".into()));
    }
    if model.is_empty() {
        return Err(AppError::Other("模型名称不能为空".into()));
    }
    openai_compatible::chat_completions_url(&base_url)?;

    let api_key = input
        .api_key
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    Ok((
        StoredAiSettings {
            base_url,
            model,
            no_auth: input.no_auth,
        },
        api_key,
    ))
}

async fn read_api_key() -> Result<Option<String>> {
    run_keyring(|| {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        }
    })
    .await
}

async fn set_api_key(api_key: String) -> Result<()> {
    run_keyring(move || {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)?.set_password(&api_key)
    })
    .await
}

async fn delete_api_key() -> Result<()> {
    run_keyring(|| {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error),
        }
    })
    .await
}

async fn run_keyring<T, F>(operation: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> keyring::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|error| AppError::Other(format!("credential task failed: {error}")))?
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_fields_and_treats_blank_key_as_preserve() {
        let (stored, key) = normalize_input(AiSettingsInput {
            base_url: "  https://example.com/v1/  ".into(),
            model: "  reader-model  ".into(),
            no_auth: false,
            api_key: Some("   ".into()),
        })
        .unwrap();

        assert_eq!(stored.base_url, "https://example.com/v1");
        assert_eq!(stored.model, "reader-model");
        assert_eq!(key, None);
    }
}
