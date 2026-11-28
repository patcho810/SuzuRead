//! OpenAI-compatible AI 配置、连接测试与流式对话。
//!
//! 非敏感配置存 SQLite，API Key 存系统 keyring；前端只拿到 `hasApiKey`。
//! 对话经 Tauri Channel 推送 [`ChatChunk`]，每个请求恰好以一个终止事件结束。

mod openai_compatible;
pub mod prompt;
mod sse;
pub mod tasks;

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio_util::sync::CancellationToken;

use crate::{
    ai::{
        openai_compatible::{ChatStreamRequest, StreamEnd},
        prompt::AiChatRequest,
    },
    db::settings::{self, StoredAiSettings},
    error::{AppError, Result},
};

const KEYRING_SERVICE: &str = "com.tauri-app.suzuread";
const KEYRING_ACCOUNT: &str = "openai-compatible-api-key";
/// 同时进行的对话上限：正常使用只有一个，防止失控的前端不断发请求。
const MAX_CONCURRENT_CHATS: usize = 4;
/// 流式回答中两次收到数据的最长间隔（本地模型首次加载可能较慢）。
const CHAT_IDLE_TIMEOUT: Duration = Duration::from_secs(120);

pub struct AiService {
    client: reqwest::Client,
    /// 进行中的对话：request_id → 取消令牌。锁只在同步代码里短暂持有，不跨 await。
    chats: Mutex<HashMap<String, CancellationToken>>,
}

/// 流式对话推给前端的事件。每个请求以恰好一个 `done` / `cancelled` / `error` 结束。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ChatChunk {
    Delta { text: String },
    Done { finish_reason: Option<String> },
    Cancelled,
    Error { message: String },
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
        Ok(Self {
            client,
            chats: Mutex::new(HashMap::new()),
        })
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

    /// 执行一次流式对话，经 `emit` 推送事件；`emit` 返回 false 表示前端已不再接收。
    ///
    /// 失败不以 `Err` 返回，而是转成 `error` 事件——流和错误走同一通道。
    pub async fn stream_chat(
        &self,
        pool: &SqlitePool,
        request: AiChatRequest,
        emit: impl FnMut(ChatChunk) -> bool,
    ) {
        let messages = prompt::build_messages(&request);
        self.stream(pool, &request.request_id, messages, emit).await;
    }

    /// 执行一次性任务（译文基稿 / 结构判断）；事件与对话走同一套协议，可同样取消。
    pub async fn stream_task(
        &self,
        pool: &SqlitePool,
        request: tasks::AiTaskRequest,
        emit: impl FnMut(ChatChunk) -> bool,
    ) {
        let messages = request.build_messages();
        self.stream(pool, request.request_id(), messages, emit)
            .await;
    }

    async fn stream(
        &self,
        pool: &SqlitePool,
        request_id: &str,
        messages: Result<Vec<prompt::PromptMessage>>,
        mut emit: impl FnMut(ChatChunk) -> bool,
    ) {
        let result = match messages {
            Ok(messages) => {
                self.run_messages(pool, request_id, &messages, &mut emit)
                    .await
            }
            Err(error) => Err(error),
        };
        let terminal = match result {
            Ok(StreamEnd::Finished { finish_reason }) => ChatChunk::Done { finish_reason },
            Ok(StreamEnd::Cancelled) => ChatChunk::Cancelled,
            Ok(StreamEnd::Disconnected) => return,
            Err(error) => ChatChunk::Error {
                message: error.to_string(),
            },
        };
        emit(terminal);
    }

    /// 请求取消；返回该请求是否仍在进行。
    pub fn cancel_chat(&self, request_id: &str) -> bool {
        match self.lock_chats().get(request_id) {
            Some(token) => {
                token.cancel();
                true
            }
            None => false,
        }
    }

    async fn run_messages(
        &self,
        pool: &SqlitePool,
        request_id: &str,
        messages: &[prompt::PromptMessage],
        emit: &mut impl FnMut(ChatChunk) -> bool,
    ) -> Result<StreamEnd> {
        let registration = self.register_chat(request_id)?;
        let (stored, api_key) = saved_credentials(pool).await?;
        let stream_request = ChatStreamRequest {
            settings: &stored,
            api_key: api_key.as_deref(),
            messages,
            idle_timeout: CHAT_IDLE_TIMEOUT,
        };
        openai_compatible::stream_chat(&self.client, &stream_request, &registration.token, |text| {
            emit(ChatChunk::Delta { text })
        })
        .await
    }

    fn register_chat(&self, request_id: &str) -> Result<ChatRegistration<'_>> {
        validate_request_id(request_id)?;
        let mut chats = self.lock_chats();
        if chats.contains_key(request_id) {
            return Err(AppError::Other("重复的对话请求 ID".into()));
        }
        if chats.len() >= MAX_CONCURRENT_CHATS {
            return Err(AppError::Other(
                "同时进行的 AI 对话过多，请等待当前回答结束".into(),
            ));
        }
        let token = CancellationToken::new();
        chats.insert(request_id.to_owned(), token.clone());
        Ok(ChatRegistration {
            chats: &self.chats,
            request_id: request_id.to_owned(),
            token,
        })
    }

    fn lock_chats(&self) -> MutexGuard<'_, HashMap<String, CancellationToken>> {
        lock_ignoring_poison(&self.chats)
    }
}

/// 进行中对话的登记；离开作用域（正常结束、取消、出错或 panic）时自动注销。
struct ChatRegistration<'a> {
    chats: &'a Mutex<HashMap<String, CancellationToken>>,
    request_id: String,
    token: CancellationToken,
}

impl Drop for ChatRegistration<'_> {
    fn drop(&mut self) {
        lock_ignoring_poison(self.chats).remove(&self.request_id);
    }
}

/// 表里只有取消令牌，某次 panic 不会让它处于不一致状态，所以直接忽略中毒。
fn lock_ignoring_poison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn validate_request_id(request_id: &str) -> Result<()> {
    let valid = !request_id.is_empty()
        && request_id.len() <= 64
        && request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if valid {
        Ok(())
    } else {
        Err(AppError::Other("对话请求 ID 无效".into()))
    }
}

/// 读取已保存的配置与密钥；配置不完整时给出可操作的提示。
async fn saved_credentials(pool: &SqlitePool) -> Result<(StoredAiSettings, Option<String>)> {
    let stored = settings::load_ai_settings(pool).await?.unwrap_or_default();
    if stored.base_url.is_empty() || stored.model.is_empty() {
        return Err(AppError::Other(
            "尚未配置 AI 服务：请在「设置 → AI 服务」填写 Base URL 和模型".into(),
        ));
    }
    if stored.no_auth {
        return Ok((stored, None));
    }
    match read_api_key().await? {
        Some(api_key) => Ok((stored, Some(api_key))),
        None => Err(AppError::Other(
            "尚未保存 API Key：请在「设置 → AI 服务」填写，或启用「无需鉴权」".into(),
        )),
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
    use serde_json::json;
    use sqlx::sqlite::SqlitePoolOptions;

    use super::*;
    use crate::ai::test_server::{write_all, write_sse_head, TestServer};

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

    #[test]
    fn serializes_chunks_as_tagged_camel_case() {
        let cases = [
            (
                ChatChunk::Delta { text: "你".into() },
                json!({ "kind": "delta", "text": "你" }),
            ),
            (
                ChatChunk::Done {
                    finish_reason: Some("stop".into()),
                },
                json!({ "kind": "done", "finishReason": "stop" }),
            ),
            (ChatChunk::Cancelled, json!({ "kind": "cancelled" })),
            (
                ChatChunk::Error {
                    message: "失败".into(),
                },
                json!({ "kind": "error", "message": "失败" }),
            ),
        ];
        for (chunk, expected) in cases {
            assert_eq!(serde_json::to_value(chunk).unwrap(), expected);
        }
    }

    #[test]
    fn registry_rejects_duplicates_and_cleans_up_on_drop() {
        let service = AiService::new().unwrap();
        let registration = service.register_chat("chat-1").unwrap();
        assert!(service.register_chat("chat-1").is_err());

        assert!(service.cancel_chat("chat-1"));
        assert!(registration.token.is_cancelled());

        drop(registration);
        assert!(!service.cancel_chat("chat-1"));
        assert!(service.register_chat("chat-1").is_ok());
    }

    #[test]
    fn registry_caps_concurrency_and_validates_ids() {
        let service = AiService::new().unwrap();
        for invalid in ["", "has space", "中文", &"x".repeat(65)] {
            assert!(service.register_chat(invalid).is_err(), "{invalid:?}");
        }

        let _held: Vec<_> = (0..MAX_CONCURRENT_CHATS)
            .map(|index| service.register_chat(&format!("chat-{index}")).unwrap())
            .collect();
        assert!(service.register_chat("one-too-many").is_err());
    }

    async fn settings_pool(base_url: Option<&str>) -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        if let Some(base_url) = base_url {
            // 无需鉴权：测试不碰系统 keyring。
            settings::save_ai_settings(
                &pool,
                &StoredAiSettings {
                    base_url: base_url.into(),
                    model: "reader-model".into(),
                    no_auth: true,
                },
            )
            .await
            .unwrap();
        }
        pool
    }

    fn request(request_id: &str) -> AiChatRequest {
        serde_json::from_value(json!({
            "requestId": request_id,
            "context": { "mode": "reading", "sourceLang": "ja", "targetLang": "zh-CN" },
            "ask": { "kind": "question", "text": "你好" }
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn stream_chat_emits_deltas_then_exactly_one_terminal_chunk() {
        let server = TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(
                stream,
                "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n".as_bytes(),
            );
        });
        let pool = settings_pool(Some(&server.base_url)).await;
        let service = AiService::new().unwrap();

        let mut chunks = Vec::new();
        service
            .stream_chat(&pool, request("chat-e2e"), |chunk| {
                chunks.push(chunk);
                true
            })
            .await;
        let raw = server.finish().await;

        assert_eq!(
            chunks,
            vec![
                ChatChunk::Delta {
                    text: "你好".into()
                },
                ChatChunk::Done {
                    finish_reason: Some("stop".into())
                },
            ]
        );
        assert!(raw.contains(r#""stream":true"#));
        assert!(!raw.to_ascii_lowercase().contains("authorization:"));
        assert!(!service.cancel_chat("chat-e2e"), "registry entry leaked");
    }

    #[tokio::test]
    async fn stream_chat_turns_setup_failures_into_a_single_error_chunk() {
        let pool = settings_pool(None).await;
        let service = AiService::new().unwrap();

        for (request_id, expected) in [("chat-1", "尚未配置"), ("bad id", "ID 无效")] {
            let mut chunks = Vec::new();
            service
                .stream_chat(&pool, request(request_id), |chunk| {
                    chunks.push(chunk);
                    true
                })
                .await;
            assert!(
                matches!(chunks.as_slice(), [ChatChunk::Error { message }] if message.contains(expected)),
                "{chunks:?}"
            );
        }
    }
}

#[cfg(test)]
mod test_server;
