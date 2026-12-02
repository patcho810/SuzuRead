//! OpenAI-compatible AI 配置、连接测试与流式对话。
//!
//! 可以配置多个服务，按用途（对话 / 翻译 / 整理）挑选。非敏感配置存 SQLite，
//! API Key 按服务存系统 keyring；前端只拿到 `hasApiKey`。
//! 对话经 Tauri Channel 推送 [`ChatChunk`]，每个请求恰好以一个终止事件结束。

mod context;
mod openai_compatible;
pub mod prompt;
pub mod reading;
mod sse;
pub mod tasks;

use std::{
    collections::{BTreeMap, HashMap},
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
    db::{
        ai_services::{self, AiRoles, StoredAiService, DEFAULT_SERVICE_ID},
        settings::StoredAiSettings,
    },
    error::{AppError, Result},
};

const KEYRING_SERVICE: &str = "com.tauri-app.suzuread";
/// 旧版唯一的 Key 账户，现在属于 `default` 服务，不用搬家。
const DEFAULT_KEYRING_ACCOUNT: &str = "openai-compatible-api-key";
/// 上下文长度（字）的默认值与允许范围。
pub const DEFAULT_CONTEXT_CHARS: u32 = 32_000;
const CONTEXT_CHARS_RANGE: std::ops::RangeInclusive<u32> = 8_000..=400_000;
const MAX_SERVICE_NAME_CHARS: usize = 60;
/// 同时进行的对话上限：正常使用只有一个，防止失控的前端不断发请求。
const MAX_CONCURRENT_CHATS: usize = 4;
/// 流式回答中两次收到数据的最长间隔（本地模型首次加载可能较慢）。
const CHAT_IDLE_TIMEOUT: Duration = Duration::from_secs(120);

pub struct AiService {
    client: reqwest::Client,
    /// 进行中的对话：request_id → 取消令牌。锁只在同步代码里短暂持有，不跨 await。
    chats: Mutex<HashMap<String, CancellationToken>>,
    /// 阅读页会话的清空次数，让清空之前开始的提问不能在清空之后入库。
    sessions: reading::Sessions,
}

/// 流式对话推给前端的事件。每个请求以恰好一个 `done` / `cancelled` / `error` 结束。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ChatChunk {
    /// 阅读页问答开始时先推送：这一轮在会话里的 id（用于重试、显示引用）。
    Turn {
        turn_id: i64,
    },
    Delta {
        text: String,
    },
    Done {
        finish_reason: Option<String>,
        /// 阅读页问答：回答里能跳转的段落标签 n → 块 id。
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        refs: BTreeMap<u32, String>,
    },
    Cancelled,
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRole {
    /// 阅读问答、翻译页问答。
    Chat,
    /// 译文基稿。
    Translate,
    /// 结构判断等整理工作。
    Organize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiServiceInput {
    /// `None` 表示新建。
    #[serde(default)]
    pub id: Option<String>,
    /// 留空时用模型名。
    #[serde(default)]
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub no_auth: bool,
    pub context_chars: u32,
    /// `None` / 空白表示沿用 keyring 中的现有 Key；明文只会从前端流向 Rust。
    #[serde(default)]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiServiceView {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub no_auth: bool,
    pub context_chars: u32,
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
            sessions: reading::Sessions::default(),
        })
    }

    pub async fn list_services(&self, pool: &SqlitePool) -> Result<Vec<AiServiceView>> {
        let mut views = Vec::new();
        for service in ai_services::list(pool).await? {
            let has_api_key =
                !service.connection.no_auth && read_api_key(&service.id).await?.is_some();
            views.push(AiServiceView::new(service, has_api_key));
        }
        Ok(views)
    }

    pub async fn save_service(
        &self,
        pool: &SqlitePool,
        input: AiServiceInput,
    ) -> Result<AiServiceView> {
        let (mut service, submitted_key) = normalize_input(input)?;
        let existing = if service.id.is_empty() {
            service.id = uuid::Uuid::new_v4().to_string();
            None
        } else {
            Some(find_service(pool, &service.id).await?)
        };
        let moves_host = existing.as_ref().is_some_and(|old| {
            !same_origin(&old.connection.base_url, &service.connection.base_url)
        });
        let old_key_auth = existing.filter(|old| !old.connection.no_auth);
        let needs_key = !service.connection.no_auth;
        if needs_key && submitted_key.is_none() {
            reusable_key(old_key_auth.as_ref(), &service).await?;
        }

        // Moving to another host: whatever key is stored for this service goes first, so
        // no failure below can ever leave it paired with the new address.
        if moves_host {
            delete_api_key(&service.id).await?;
        }
        // Otherwise credentials change only after the configuration is saved, so a failed
        // save never leaves a service that needs a key without one.
        ai_services::upsert(pool, &service).await?;
        match submitted_key.filter(|_| needs_key) {
            Some(api_key) => set_api_key(&service.id, api_key).await?,
            None if !needs_key && old_key_auth.is_some() => delete_api_key(&service.id).await?,
            None => {}
        }
        Ok(AiServiceView::new(service, needs_key))
    }

    /// 删除服务及其 Key；指向它的用途会回落到列表里第一个服务。
    pub async fn delete_service(&self, pool: &SqlitePool, id: &str) -> Result<()> {
        let service = find_service(pool, id).await?;
        ai_services::delete(pool, id).await?;
        if !service.connection.no_auth {
            delete_api_key(&service.id).await?;
        }
        Ok(())
    }

    /// 每种用途实际会用的服务 id（没有任何服务时为空）。
    pub async fn get_roles(&self, pool: &SqlitePool) -> Result<AiRoles> {
        let services = ai_services::list(pool).await?;
        let roles = ai_services::load_roles(pool).await?;
        let effective = |role| resolve_role(&services, &roles, role).map(|s| s.id.clone());
        Ok(AiRoles {
            chat: effective(AiRole::Chat),
            translate: effective(AiRole::Translate),
            organize: effective(AiRole::Organize),
        })
    }

    pub async fn save_roles(&self, pool: &SqlitePool, roles: AiRoles) -> Result<AiRoles> {
        ai_services::save_roles(pool, &roles).await?;
        self.get_roles(pool).await
    }

    /// 用表单草稿测试连接，不保存。
    pub async fn test_service(
        &self,
        pool: &SqlitePool,
        input: AiServiceInput,
    ) -> Result<AiConnectionTestResult> {
        let (service, submitted_key) = normalize_input(input)?;
        let api_key = if service.connection.no_auth {
            None
        } else if let Some(api_key) = submitted_key {
            Some(api_key)
        } else {
            let saved = match service.id.as_str() {
                "" => None,
                id => Some(find_service(pool, id).await?),
            };
            Some(
                reusable_key(
                    saved.filter(|old| !old.connection.no_auth).as_ref(),
                    &service,
                )
                .await?,
            )
        };

        openai_compatible::test_connection(&self.client, &service.connection, api_key.as_deref())
            .await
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
        self.stream(pool, AiRole::Chat, &request.request_id, messages, emit)
            .await;
    }

    /// 执行一次性任务（译文基稿 / 结构判断）；事件与对话走同一套协议，可同样取消。
    pub async fn stream_task(
        &self,
        pool: &SqlitePool,
        request: tasks::AiTaskRequest,
        emit: impl FnMut(ChatChunk) -> bool,
    ) {
        let messages = request.build_messages();
        self.stream(pool, request.role(), request.request_id(), messages, emit)
            .await;
    }

    async fn stream(
        &self,
        pool: &SqlitePool,
        role: AiRole,
        request_id: &str,
        messages: Result<Vec<prompt::PromptMessage>>,
        mut emit: impl FnMut(ChatChunk) -> bool,
    ) {
        let result = match messages {
            Ok(messages) => {
                self.run_messages(pool, role, request_id, &messages, &mut emit)
                    .await
            }
            Err(error) => Err(error),
        };
        let terminal = match result {
            Ok(StreamEnd::Finished { finish_reason }) => ChatChunk::Done {
                finish_reason,
                refs: BTreeMap::new(),
            },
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
        role: AiRole,
        request_id: &str,
        messages: &[prompt::PromptMessage],
        emit: &mut impl FnMut(ChatChunk) -> bool,
    ) -> Result<StreamEnd> {
        let registration = self.register_chat(request_id)?;
        let (service, api_key) = saved_credentials(pool, role).await?;
        self.stream_registered(
            &registration,
            &service,
            api_key.as_deref(),
            messages,
            |text| emit(ChatChunk::Delta { text }),
        )
        .await
    }

    /// 用已登记的请求和选好的服务发送 `messages`，正文增量交给 `on_delta`。
    async fn stream_registered(
        &self,
        registration: &ChatRegistration<'_>,
        service: &StoredAiService,
        api_key: Option<&str>,
        messages: &[prompt::PromptMessage],
        on_delta: impl FnMut(String) -> bool,
    ) -> Result<StreamEnd> {
        let stream_request = ChatStreamRequest {
            settings: &service.connection,
            api_key,
            messages,
            idle_timeout: CHAT_IDLE_TIMEOUT,
        };
        openai_compatible::stream_chat(&self.client, &stream_request, &registration.token, on_delta)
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

fn resolve_role<'a>(
    services: &'a [StoredAiService],
    roles: &AiRoles,
    role: AiRole,
) -> Option<&'a StoredAiService> {
    let assigned = match role {
        AiRole::Chat => &roles.chat,
        AiRole::Translate => &roles.translate,
        AiRole::Organize => &roles.organize,
    };
    services
        .iter()
        .find(|service| Some(&service.id) == assigned.as_ref())
        .or_else(|| services.first())
}

/// 表单没填 Key 时沿用已保存的 Key。地址换了主机就不再沿用：旧 Key 不该发给另一家服务。
async fn reusable_key(saved: Option<&StoredAiService>, draft: &StoredAiService) -> Result<String> {
    let Some(saved) = saved else {
        return Err(AppError::Other(
            "API Key 尚未保存；请输入 Key，或启用“无需鉴权”".into(),
        ));
    };
    if !same_origin(&saved.connection.base_url, &draft.connection.base_url) {
        return Err(AppError::Other(
            "服务地址换了主机，请重新输入这个服务的 API Key".into(),
        ));
    }
    read_api_key(&saved.id)
        .await?
        .ok_or_else(|| AppError::Other("API Key 尚未保存；请输入 Key，或启用“无需鉴权”".into()))
}

/// 协议、主机和端口都相同。
fn same_origin(a: &str, b: &str) -> bool {
    let origin = |url: &str| {
        reqwest::Url::parse(url).ok().map(|url| {
            (
                url.scheme().to_owned(),
                url.host_str().map(str::to_ascii_lowercase),
                url.port_or_known_default(),
            )
        })
    };
    matches!((origin(a), origin(b)), (Some(a), Some(b)) if a == b)
}

async fn find_service(pool: &SqlitePool, id: &str) -> Result<StoredAiService> {
    ai_services::list(pool)
        .await?
        .into_iter()
        .find(|service| service.id == id)
        .ok_or_else(|| AppError::Other("AI 服务不存在".into()))
}

/// 按用途取服务与密钥；没配好时给出可操作的提示。
async fn saved_credentials(
    pool: &SqlitePool,
    role: AiRole,
) -> Result<(StoredAiService, Option<String>)> {
    let services = ai_services::list(pool).await?;
    let roles = ai_services::load_roles(pool).await?;
    let Some(service) = resolve_role(&services, &roles, role) else {
        return Err(AppError::Other(
            "尚未配置 AI 服务：请在「设置 → AI 服务」添加".into(),
        ));
    };
    if service.connection.no_auth {
        return Ok((service.clone(), None));
    }
    match read_api_key(&service.id).await? {
        Some(api_key) => Ok((service.clone(), Some(api_key))),
        None => Err(AppError::Other(format!(
            "服务「{}」尚未保存 API Key：请在「设置 → AI 服务」填写，或启用「无需鉴权」",
            service.name
        ))),
    }
}

impl AiServiceView {
    fn new(service: StoredAiService, has_api_key: bool) -> Self {
        Self {
            id: service.id,
            name: service.name,
            base_url: service.connection.base_url,
            model: service.connection.model,
            no_auth: service.connection.no_auth,
            context_chars: service.context_chars,
            has_api_key,
        }
    }
}

/// 返回整理好的服务（新建时 id 为空）与本次提交的 Key。
fn normalize_input(input: AiServiceInput) -> Result<(StoredAiService, Option<String>)> {
    let base_url = input.base_url.trim().trim_end_matches('/').to_owned();
    let model = input.model.trim().to_owned();
    if base_url.is_empty() {
        return Err(AppError::Other("Base URL 不能为空".into()));
    }
    if model.is_empty() {
        return Err(AppError::Other("模型名称不能为空".into()));
    }
    openai_compatible::chat_completions_url(&base_url)?;
    if !CONTEXT_CHARS_RANGE.contains(&input.context_chars) {
        return Err(AppError::Other(format!(
            "上下文长度应在 {} 到 {} 字之间",
            CONTEXT_CHARS_RANGE.start(),
            CONTEXT_CHARS_RANGE.end()
        )));
    }
    let name = match input.name.trim() {
        "" => model.as_str(),
        name => name,
    }
    .chars()
    .take(MAX_SERVICE_NAME_CHARS)
    .collect();

    let api_key = input
        .api_key
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    Ok((
        StoredAiService {
            id: input.id.unwrap_or_default(),
            name,
            connection: StoredAiSettings {
                base_url,
                model,
                no_auth: input.no_auth,
            },
            context_chars: input.context_chars,
        },
        api_key,
    ))
}

fn keyring_account(service_id: &str) -> String {
    if service_id == DEFAULT_SERVICE_ID {
        DEFAULT_KEYRING_ACCOUNT.into()
    } else {
        format!("ai-service:{service_id}")
    }
}

fn keyring_entry(service_id: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &keyring_account(service_id))
}

async fn read_api_key(service_id: &str) -> Result<Option<String>> {
    let id = service_id.to_owned();
    run_keyring(move || match keyring_entry(&id)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error),
    })
    .await
}

async fn set_api_key(service_id: &str, api_key: String) -> Result<()> {
    let id = service_id.to_owned();
    run_keyring(move || keyring_entry(&id)?.set_password(&api_key)).await
}

async fn delete_api_key(service_id: &str) -> Result<()> {
    let id = service_id.to_owned();
    run_keyring(move || match keyring_entry(&id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error),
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
    use crate::db::settings;

    fn input(id: Option<&str>, base_url: &str, model: &str) -> AiServiceInput {
        AiServiceInput {
            id: id.map(str::to_owned),
            name: String::new(),
            base_url: base_url.into(),
            model: model.into(),
            // 无需鉴权：测试不碰系统 keyring。
            no_auth: true,
            context_chars: DEFAULT_CONTEXT_CHARS,
            api_key: None,
        }
    }

    #[test]
    fn normalizes_fields_and_treats_blank_key_as_preserve() {
        let mut raw = input(None, "  https://example.com/v1/  ", "  reader-model  ");
        raw.api_key = Some("   ".into());
        let (service, key) = normalize_input(raw).unwrap();

        assert_eq!(service.connection.base_url, "https://example.com/v1");
        assert_eq!(service.connection.model, "reader-model");
        assert_eq!(service.name, "reader-model");
        assert_eq!(key, None);

        for chars in [0, 7_999, 400_001] {
            let mut raw = input(None, "https://example.com/v1", "m");
            raw.context_chars = chars;
            assert!(normalize_input(raw).is_err(), "{chars}");
        }
    }

    #[test]
    fn a_saved_key_follows_only_the_same_host() {
        assert!(same_origin(
            "https://api.example.com/v1",
            "https://API.example.com:443/v2"
        ));
        assert!(!same_origin(
            "https://api.example.com/v1",
            "https://other.example.com/v1"
        ));
        assert!(!same_origin(
            "http://localhost:8080/v1",
            "http://localhost:8081/v1"
        ));
        assert!(!same_origin(
            "http://api.example.com/v1",
            "https://api.example.com/v1"
        ));
    }

    #[test]
    fn default_service_keeps_the_old_keyring_account() {
        assert_eq!(keyring_account("default"), "openai-compatible-api-key");
        assert_eq!(keyring_account("abc"), "ai-service:abc");
    }

    #[tokio::test]
    async fn services_roles_and_deletion_fall_back_to_the_first_service() {
        let pool = settings_pool(None).await;
        let service = AiService::new().unwrap();
        assert_eq!(service.get_roles(&pool).await.unwrap(), AiRoles::default());

        let first = service
            .save_service(&pool, input(None, "http://one.test/v1", "big"))
            .await
            .unwrap();
        let second = service
            .save_service(&pool, input(None, "http://two.test/v1", "small"))
            .await
            .unwrap();
        // Editing keeps the position; an unknown id is rejected.
        service
            .save_service(
                &pool,
                input(Some(&first.id), "http://one.test/v1", "bigger"),
            )
            .await
            .unwrap();
        assert!(service
            .save_service(&pool, input(Some("nope"), "http://x.test/v1", "m"))
            .await
            .is_err());
        let ids: Vec<String> = service
            .list_services(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, [first.id.clone(), second.id.clone()]);

        let roles = service
            .save_roles(
                &pool,
                AiRoles {
                    organize: Some(second.id.clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(roles.chat.as_deref(), Some(first.id.as_str()));
        assert_eq!(roles.organize.as_deref(), Some(second.id.as_str()));
        let (used, _) = saved_credentials(&pool, AiRole::Organize).await.unwrap();
        assert_eq!(used.connection.model, "small");

        service.delete_service(&pool, &second.id).await.unwrap();
        let (used, _) = saved_credentials(&pool, AiRole::Organize).await.unwrap();
        assert_eq!(used.connection.model, "bigger");
    }

    #[tokio::test]
    async fn a_new_service_needs_a_key_unless_it_needs_no_auth() {
        let pool = settings_pool(None).await;
        let mut raw = input(None, "https://example.com/v1", "m");
        raw.no_auth = false;
        let service = AiService::new().unwrap();
        assert!(service.save_service(&pool, raw).await.is_err());
        assert!(service.list_services(&pool).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_old_single_configuration_becomes_the_default_service_once() {
        let pool = settings_pool(None).await;
        let old = StoredAiSettings {
            base_url: "https://example.com/v1".into(),
            model: "old-model".into(),
            no_auth: false,
        };
        settings::save_ai_settings(&pool, &old).await.unwrap();

        for _ in 0..2 {
            ai_services::migrate_single_config(&pool, DEFAULT_CONTEXT_CHARS)
                .await
                .unwrap();
        }
        let services = ai_services::list(&pool).await.unwrap();
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].id, DEFAULT_SERVICE_ID);
        assert_eq!(services[0].name, "old-model");
        assert_eq!(services[0].connection, old);
        assert_eq!(services[0].context_chars, DEFAULT_CONTEXT_CHARS);
        assert_eq!(settings::load_ai_settings(&pool).await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_old_configuration_survives_a_service_added_before_it_migrated() {
        let pool = settings_pool(None).await;
        let old = StoredAiSettings {
            base_url: "https://example.com/v1".into(),
            model: "old-model".into(),
            no_auth: false,
        };
        settings::save_ai_settings(&pool, &old).await.unwrap();
        // A failed migration at startup let the user add a service first.
        let added = AiService::new()
            .unwrap()
            .save_service(&pool, input(None, "http://new.test/v1", "new"))
            .await
            .unwrap();

        ai_services::migrate_single_config(&pool, DEFAULT_CONTEXT_CHARS)
            .await
            .unwrap();
        let ids: Vec<String> = ai_services::list(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|service| service.id)
            .collect();
        assert_eq!(ids, [added.id, DEFAULT_SERVICE_ID.to_owned()]);
        assert_eq!(settings::load_ai_settings(&pool).await.unwrap(), None);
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
                    refs: BTreeMap::new(),
                },
                json!({ "kind": "done", "finishReason": "stop" }),
            ),
            (
                ChatChunk::Done {
                    finish_reason: None,
                    refs: BTreeMap::from([(3, "b3".to_owned())]),
                },
                json!({ "kind": "done", "finishReason": null, "refs": { "3": "b3" } }),
            ),
            (ChatChunk::Cancelled, json!({ "kind": "cancelled" })),
            (
                ChatChunk::Turn { turn_id: 7 },
                json!({ "kind": "turn", "turnId": 7 }),
            ),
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
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        if let Some(base_url) = base_url {
            AiService::new()
                .unwrap()
                .save_service(&pool, input(None, base_url, "reader-model"))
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
                    finish_reason: Some("stop".into()),
                    refs: BTreeMap::new(),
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
