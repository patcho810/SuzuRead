//! OpenAI-compatible Chat Completions：连接测试（非流式）与流式对话（SSE）。

use std::{
    future::Future,
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use reqwest::{header, Client, Url};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::{
    ai::{prompt::PromptMessage, sse::SseDecoder, AiConnectionTestResult},
    db::settings::StoredAiSettings,
    error::{AppError, Result},
};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
/// 一次流式回答的原始字节上限（正常回答远小于此）。
const MAX_STREAM_BYTES: usize = 8 * 1024 * 1024;
/// 流式对话的总时长上限，覆盖 client 默认的 30 秒总超时。
const CHAT_TOTAL_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const TEST_TIMEOUT_HINT: &str = "总超时 30 秒";
const CHAT_TIMEOUT_HINT: &str = "连接上限 10 秒，总时长上限 10 分钟";

pub(super) fn chat_completions_url(base_url: &str) -> Result<Url> {
    let mut url =
        Url::parse(base_url).map_err(|error| AppError::Other(format!("Base URL 无效：{error}")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::Other("Base URL 仅支持 http 或 https 协议".into()));
    }
    if url.host_str().is_none() {
        return Err(AppError::Other("Base URL 缺少主机名".into()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::Other("Base URL 不应包含用户名或密码".into()));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError::Other("Base URL 不应包含查询参数或片段".into()));
    }

    let base_path = url.path().trim_end_matches('/');
    let path = if base_path.ends_with("/chat/completions") {
        base_path.to_owned()
    } else if base_path.is_empty() {
        "/chat/completions".to_owned()
    } else {
        format!("{base_path}/chat/completions")
    };
    url.set_path(&path);
    Ok(url)
}

pub(super) async fn test_connection(
    client: &Client,
    settings: &StoredAiSettings,
    api_key: Option<&str>,
) -> Result<AiConnectionTestResult> {
    let url = chat_completions_url(&settings.base_url)?;
    let started = Instant::now();
    let mut request = client.post(url).json(&json!({
        "model": settings.model,
        "messages": [
            { "role": "user", "content": "Reply with exactly: OK" }
        ],
        "stream": false
    }));
    if let Some(api_key) = api_key {
        request = request.bearer_auth(api_key);
    }

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            return Ok(AiConnectionTestResult {
                ok: false,
                message: network_error_message(&error, TEST_TIMEOUT_HINT),
                latency_ms: elapsed_ms(started),
                http_status: error.status().map(|status| status.as_u16()),
                model: None,
            });
        }
    };

    let status = response.status();
    let body = match read_response_body(response).await {
        Ok(body) => body,
        Err(message) => {
            return Ok(AiConnectionTestResult {
                ok: false,
                message,
                latency_ms: elapsed_ms(started),
                http_status: Some(status.as_u16()),
                model: None,
            });
        }
    };

    if !status.is_success() {
        return Ok(AiConnectionTestResult {
            ok: false,
            message: format!(
                "服务返回 HTTP {}：{}",
                status.as_u16(),
                provider_error_message(&body)
            ),
            latency_ms: elapsed_ms(started),
            http_status: Some(status.as_u16()),
            model: None,
        });
    }

    let payload: Value = match serde_json::from_str(&body) {
        Ok(payload) => payload,
        Err(error) => {
            return Ok(AiConnectionTestResult {
                ok: false,
                message: format!("服务返回成功状态，但响应不是有效 JSON：{error}"),
                latency_ms: elapsed_ms(started),
                http_status: Some(status.as_u16()),
                model: None,
            });
        }
    };
    let has_choice = payload
        .get("choices")
        .and_then(Value::as_array)
        .is_some_and(|choices| !choices.is_empty());
    if !has_choice {
        return Ok(AiConnectionTestResult {
            ok: false,
            message: "服务返回成功状态，但缺少 Chat Completions 的 choices 字段".into(),
            latency_ms: elapsed_ms(started),
            http_status: Some(status.as_u16()),
            model: None,
        });
    }

    Ok(AiConnectionTestResult {
        ok: true,
        message: "连接成功，模型已返回 Chat Completions 响应".into(),
        latency_ms: elapsed_ms(started),
        http_status: Some(status.as_u16()),
        model: payload
            .get("model")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

/// 一次流式请求的输入。
pub(super) struct ChatStreamRequest<'a> {
    pub settings: &'a StoredAiSettings,
    pub api_key: Option<&'a str>,
    pub messages: &'a [PromptMessage],
    /// 两次收到数据之间允许的最长间隔。
    pub idle_timeout: Duration,
}

/// 流式对话的结束方式；失败走 `Err`。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum StreamEnd {
    Finished {
        finish_reason: Option<String>,
    },
    Cancelled,
    /// 前端已不再接收事件（窗口关闭或页面刷新）。
    Disconnected,
}

/// 发起流式对话，把正文增量交给 `on_delta`；`on_delta` 返回 false 表示接收方已离开。
///
/// 同一网络块里的多个增量合并成一次回调，减少前端重渲染。
pub(super) async fn stream_chat(
    client: &Client,
    request: &ChatStreamRequest<'_>,
    cancel: &CancellationToken,
    mut on_delta: impl FnMut(String) -> bool,
) -> Result<StreamEnd> {
    let url = chat_completions_url(&request.settings.base_url)?;
    let mut builder = client
        .post(url)
        .timeout(CHAT_TOTAL_TIMEOUT)
        .header(header::ACCEPT, "text/event-stream")
        .json(&json!({
            "model": request.settings.model,
            "messages": request.messages,
            "stream": true,
        }));
    if let Some(api_key) = request.api_key {
        builder = builder.bearer_auth(api_key);
    }

    let idle = request.idle_timeout;
    let response = match guarded(cancel, idle, builder.send()).await? {
        None => return Ok(StreamEnd::Cancelled),
        Some(Ok(response)) => response,
        Some(Err(error)) => {
            return Err(AppError::Other(network_error_message(
                &error,
                CHAT_TIMEOUT_HINT,
            )))
        }
    };

    let status = response.status();
    if !status.is_success() {
        let detail = match guarded(cancel, idle, read_response_body(response)).await? {
            None => return Ok(StreamEnd::Cancelled),
            Some(Ok(body)) => provider_error_message(&body),
            Some(Err(message)) => message,
        };
        return Err(AppError::Other(format!(
            "服务返回 HTTP {}：{detail}",
            status.as_u16()
        )));
    }

    if is_json(&response) {
        let body = match guarded(cancel, idle, read_response_body(response)).await? {
            None => return Ok(StreamEnd::Cancelled),
            Some(Ok(body)) => body,
            Some(Err(message)) => return Err(AppError::Other(message)),
        };
        return complete_from_json(&body, on_delta);
    }

    let mut decoder = SseDecoder::default();
    let mut state = StreamState::default();
    let mut stream = response.bytes_stream();
    let mut received = 0_usize;
    while !state.done {
        let chunk = match guarded(cancel, idle, stream.next()).await? {
            None => return Ok(StreamEnd::Cancelled),
            Some(None) => break,
            Some(Some(Ok(chunk))) => chunk,
            Some(Some(Err(error))) => return Err(AppError::Other(stream_error_message(&error))),
        };
        received = received.saturating_add(chunk.len());
        if received > MAX_STREAM_BYTES {
            return Err(AppError::Other("回答数据超过 8 MB，已停止读取".into()));
        }
        let delta = state.absorb(decoder.push(&chunk)?)?;
        if !delta.is_empty() && !on_delta(delta) {
            return Ok(StreamEnd::Disconnected);
        }
    }
    if !state.done {
        // 没收到 [DONE] 就断开：冲出最后一个没以空行收尾的事件。
        let delta = state.absorb(decoder.finish().into_iter().collect())?;
        if !delta.is_empty() && !on_delta(delta) {
            return Ok(StreamEnd::Disconnected);
        }
    }
    state.finish()
}

/// 等待 `future`，同时响应取消（`Ok(None)`）与空闲超时（`Err`）。
async fn guarded<T>(
    cancel: &CancellationToken,
    idle: Duration,
    future: impl Future<Output = T>,
) -> Result<Option<T>> {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Ok(None),
        result = tokio::time::timeout(idle, future) => {
            result.map(Some).map_err(|_| idle_timeout_error(idle))
        }
    }
}

/// SSE 事件的累积状态。
#[derive(Default)]
struct StreamState {
    finish_reason: Option<String>,
    /// 是否收到过正文。
    produced: bool,
    /// 是否已收到 `[DONE]`。
    done: bool,
}

impl StreamState {
    /// 处理一批事件，返回其中正文增量的拼接；`[DONE]` 之后的事件忽略。
    fn absorb(&mut self, events: Vec<String>) -> Result<String> {
        let mut delta = String::new();
        for data in events {
            if self.done {
                break;
            }
            let data = data.trim();
            if data == "[DONE]" {
                self.done = true;
                continue;
            }
            // 非 JSON 的事件（个别服务的心跳文本）直接跳过。
            let Ok(payload) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(error) = payload.get("error").filter(|error| !error.is_null()) {
                return Err(payload_error(error));
            }
            // 空 choices 的块（usage 统计、内容审查结果）没有正文。
            let Some(choice) = payload.pointer("/choices/0") else {
                continue;
            };
            // 只取正文；推理模型的 reasoning_content 不展示。
            if let Some(content) = choice.pointer("/delta/content").and_then(Value::as_str) {
                delta.push_str(content);
            }
            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                self.finish_reason = Some(reason.to_owned());
            }
        }
        if !delta.is_empty() {
            self.produced = true;
        }
        Ok(delta)
    }

    fn finish(self) -> Result<StreamEnd> {
        if self.produced {
            Ok(StreamEnd::Finished {
                finish_reason: self.finish_reason,
            })
        } else {
            Err(AppError::Other(empty_answer_message(
                self.finish_reason.as_deref(),
            )))
        }
    }
}

/// 服务忽略了 `stream: true`、一次性返回完整 JSON：整段当作一个增量。
fn complete_from_json(body: &str, mut on_delta: impl FnMut(String) -> bool) -> Result<StreamEnd> {
    let payload: Value = serde_json::from_str(body)
        .map_err(|error| AppError::Other(format!("服务返回的响应不是有效 JSON：{error}")))?;
    if let Some(error) = payload.get("error").filter(|error| !error.is_null()) {
        return Err(payload_error(error));
    }
    let choice = payload.pointer("/choices/0");
    let content = choice
        .and_then(|choice| choice.pointer("/message/content"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let finish_reason = choice
        .and_then(|choice| choice.get("finish_reason"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    if content.is_empty() {
        return Err(AppError::Other(empty_answer_message(
            finish_reason.as_deref(),
        )));
    }
    if !on_delta(content.to_owned()) {
        return Ok(StreamEnd::Disconnected);
    }
    Ok(StreamEnd::Finished { finish_reason })
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("application/json")
        })
}

async fn read_response_body(response: reqwest::Response) -> std::result::Result<String, String> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err("服务响应超过 1 MB，已停止读取".into());
    }

    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| format!("服务已响应，但读取响应失败：{error}"))?;
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("服务响应超过 1 MB，已停止读取".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| "服务响应不是有效 UTF-8 文本".into())
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().min(u64::MAX as u128) as u64
}

fn network_error_message(error: &reqwest::Error, timeout_hint: &str) -> String {
    if error.is_timeout() {
        format!("连接超时（{timeout_hint}）")
    } else if error.is_connect() {
        format!("无法连接到服务：{}", describe_error(error))
    } else {
        format!("请求失败：{}", describe_error(error))
    }
}

fn stream_error_message(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "回答时间超过 10 分钟上限，已中断".into()
    } else {
        format!("连接中断：{}", describe_error(error))
    }
}

fn idle_timeout_error(idle: Duration) -> AppError {
    AppError::Other(format!(
        "服务超过 {} 秒没有返回新内容，已中断",
        idle.as_secs().max(1)
    ))
}

/// reqwest 的错误文本只到「请求哪个 URL 失败」，真正原因（如连接被拒）在 source 链末端。
fn describe_error(error: &reqwest::Error) -> String {
    let mut root = None;
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        root = Some(inner);
        source = inner.source();
    }
    match root {
        Some(root) => format!("{error}（{root}）"),
        None => error.to_string(),
    }
}

fn empty_answer_message(finish_reason: Option<&str>) -> String {
    match finish_reason {
        Some("length") => "模型在输出正文前就达到了长度上限，没有返回内容".into(),
        Some("content_filter") => "回答被服务商的内容过滤拦截".into(),
        _ => "模型没有返回任何内容".into(),
    }
}

fn payload_error(error: &Value) -> AppError {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map_or_else(|| "服务未提供错误详情".into(), truncate_message);
    AppError::Other(format!("服务返回错误：{message}"))
}

fn provider_error_message(body: &str) -> String {
    let parsed: Option<String> = serde_json::from_str::<Value>(body).ok().and_then(|value| {
        value
            .pointer("/error/message")
            .or_else(|| value.get("message"))
            .or_else(|| value.get("detail"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    });
    truncate_message(parsed.as_deref().unwrap_or(body))
}

fn truncate_message(value: &str) -> String {
    let compact = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        return "服务未提供错误详情".into();
    }
    let mut chars = compact.chars();
    let shortened: String = chars.by_ref().take(360).collect();
    if chars.next().is_some() {
        format!("{shortened}…")
    } else {
        shortened
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::test_server::{
        wait_for_disconnect, write_all, write_json, write_sse_head, TestServer,
    };

    const FIRST_DELTA: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"第一段\"}}]}\n\n";

    fn settings(base_url: &str) -> StoredAiSettings {
        StoredAiSettings {
            base_url: base_url.into(),
            model: "reader-model".into(),
            no_auth: false,
        }
    }

    fn messages() -> Vec<PromptMessage> {
        vec![PromptMessage {
            role: "user",
            content: "你好".into(),
        }]
    }

    /// 以给定空闲超时跑一次流式请求，收集所有增量。
    async fn collect(server: &TestServer, idle: Duration) -> (Result<StreamEnd>, Vec<String>) {
        let settings = settings(&server.base_url);
        let messages = messages();
        let request = ChatStreamRequest {
            settings: &settings,
            api_key: Some("test-key"),
            messages: &messages,
            idle_timeout: idle,
        };
        let mut deltas = Vec::new();
        let result = stream_chat(
            &Client::new(),
            &request,
            &CancellationToken::new(),
            |delta| {
                deltas.push(delta);
                true
            },
        )
        .await;
        (result, deltas)
    }

    /// 先发一段正文然后不再发送，直到客户端断开。
    fn stall_after_first_delta() -> TestServer {
        TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(stream, FIRST_DELTA.as_bytes());
            wait_for_disconnect(stream);
        })
    }

    #[test]
    fn appends_chat_completions_to_versioned_base_url() {
        assert_eq!(
            chat_completions_url("https://example.com/openai/v1")
                .unwrap()
                .as_str(),
            "https://example.com/openai/v1/chat/completions"
        );
    }

    #[test]
    fn preserves_a_full_chat_completions_endpoint() {
        assert_eq!(
            chat_completions_url("http://127.0.0.1:11434/v1/chat/completions")
                .unwrap()
                .as_str(),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
    }

    #[test]
    fn rejects_credentials_embedded_in_url() {
        assert!(chat_completions_url("https://user:pass@example.com/v1").is_err());
    }

    #[test]
    fn extracts_and_truncates_provider_errors() {
        assert_eq!(
            provider_error_message(r#"{"error":{"message":"bad model"}}"#),
            "bad model"
        );
        assert!(truncate_message(&"x".repeat(500)).ends_with('…'));
    }

    #[tokio::test]
    async fn sends_a_real_compatible_request_and_validates_the_response() {
        let server = TestServer::start(|stream| {
            write_json(
                stream,
                "200 OK",
                r#"{"id":"chatcmpl-test","model":"reader-model","choices":[{"message":{"role":"assistant","content":"OK"}}]}"#,
            );
        });

        let result = test_connection(
            &Client::new(),
            &settings(&server.base_url),
            Some("test-key"),
        )
        .await
        .unwrap();

        let request = server.finish().await;
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key"));
        assert!(request.contains(r#""model":"reader-model""#));
        assert!(request.contains(r#""stream":false"#));
        assert!(result.ok);
        assert_eq!(result.http_status, Some(200));
        assert_eq!(result.model.as_deref(), Some("reader-model"));
    }

    #[test]
    fn merges_deltas_within_one_network_chunk() {
        let mut state = StreamState::default();
        let delta = state
            .absorb(vec![
                r#"{"choices":[{"delta":{"role":"assistant","reasoning_content":"思考"}}]}"#.into(),
                r#"{"choices":[{"delta":{"content":"你"}}]}"#.into(),
                "not json".into(),
                r#"{"choices":[],"usage":{"total_tokens":3}}"#.into(),
                r#"{"choices":[{"delta":{"content":"好"},"finish_reason":"stop"}]}"#.into(),
                "[DONE]".into(),
                r#"{"choices":[{"delta":{"content":"多余"}}]}"#.into(),
            ])
            .unwrap();
        assert_eq!(delta, "你好");
        assert!(state.done);
        assert_eq!(state.finish_reason.as_deref(), Some("stop"));
    }

    #[tokio::test]
    async fn streams_sse_deltas_with_the_saved_credentials() {
        let server = TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(stream, b": keep-alive\n\n");
            write_all(
                stream,
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"思考\"}}]}\n\n".as_bytes(),
            );
            write_all(
                stream,
                "data: {\"choices\":[{\"delta\":{\"content\":\"你\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"好\"}}]}\n\n".as_bytes(),
            );
            write_all(
                stream,
                b"data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
            );
        });

        let (result, deltas) = collect(&server, Duration::from_secs(5)).await;
        let request = server.finish().await;

        assert_eq!(
            result.unwrap(),
            StreamEnd::Finished {
                finish_reason: Some("stop".into())
            }
        );
        assert_eq!(deltas.concat(), "你好");
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key"));
        assert!(request.contains(r#""stream":true"#));
        assert!(request.contains(r#""content":"你好""#));
    }

    #[tokio::test]
    async fn reports_the_provider_message_for_error_statuses() {
        let server = TestServer::start(|stream| {
            write_json(
                stream,
                "400 Bad Request",
                r#"{"error":{"message":"model not found"}}"#,
            );
        });
        let (result, deltas) = collect(&server, Duration::from_secs(5)).await;
        server.finish().await;

        let message = result.unwrap_err().to_string();
        assert!(message.contains("HTTP 400"), "{message}");
        assert!(message.contains("model not found"), "{message}");
        assert!(deltas.is_empty());
    }

    #[tokio::test]
    async fn falls_back_to_a_complete_json_answer() {
        let server = TestServer::start(|stream| {
            write_json(
                stream,
                "200 OK",
                r#"{"choices":[{"message":{"role":"assistant","content":"完整回答"},"finish_reason":"stop"}]}"#,
            );
        });
        let (result, deltas) = collect(&server, Duration::from_secs(5)).await;
        server.finish().await;

        assert_eq!(
            result.unwrap(),
            StreamEnd::Finished {
                finish_reason: Some("stop".into())
            }
        );
        assert_eq!(deltas, vec!["完整回答"]);
    }

    #[tokio::test]
    async fn surfaces_an_error_event_mid_stream() {
        let server = TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(stream, FIRST_DELTA.as_bytes());
            write_all(
                stream,
                b"data: {\"error\":{\"message\":\"rate limited\"}}\n\n",
            );
        });
        let (result, _) = collect(&server, Duration::from_secs(5)).await;
        server.finish().await;

        let message = result.unwrap_err().to_string();
        assert!(message.contains("rate limited"), "{message}");
    }

    #[tokio::test]
    async fn accepts_a_stream_that_ends_without_done() {
        let server = TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(
                stream,
                "data: {\"choices\":[{\"delta\":{\"content\":\"尾\"}}]}".as_bytes(),
            );
        });
        let (result, deltas) = collect(&server, Duration::from_secs(5)).await;
        server.finish().await;

        assert_eq!(
            result.unwrap(),
            StreamEnd::Finished {
                finish_reason: None
            }
        );
        assert_eq!(deltas, vec!["尾"]);
    }

    #[tokio::test]
    async fn rejects_a_stream_without_any_content() {
        let server = TestServer::start(|stream| {
            write_sse_head(stream);
            write_all(
                stream,
                b"data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
            );
        });
        let (result, deltas) = collect(&server, Duration::from_secs(5)).await;
        server.finish().await;

        let message = result.unwrap_err().to_string();
        assert!(message.contains("长度上限"), "{message}");
        assert!(deltas.is_empty());
    }

    #[tokio::test]
    async fn times_out_when_the_stream_goes_quiet() {
        let server = stall_after_first_delta();
        let (result, deltas) = collect(&server, Duration::from_millis(200)).await;
        server.finish().await;

        let message = result.unwrap_err().to_string();
        assert!(message.contains("没有返回新内容"), "{message}");
        assert_eq!(deltas, vec!["第一段"]);
    }

    #[tokio::test]
    async fn cancels_while_waiting_for_more_data() {
        let server = stall_after_first_delta();
        let settings = settings(&server.base_url);
        let messages = messages();
        let request = ChatStreamRequest {
            settings: &settings,
            api_key: None,
            messages: &messages,
            idle_timeout: Duration::from_secs(30),
        };
        let cancel = CancellationToken::new();
        let trigger = cancel.clone();

        let result = tokio::time::timeout(
            Duration::from_secs(5),
            stream_chat(&Client::new(), &request, &cancel, |_| {
                trigger.cancel();
                true
            }),
        )
        .await
        .expect("cancelling should end the stream promptly");
        server.finish().await;

        assert_eq!(result.unwrap(), StreamEnd::Cancelled);
    }

    #[tokio::test]
    async fn stops_when_the_receiver_is_gone() {
        let server = stall_after_first_delta();
        let settings = settings(&server.base_url);
        let messages = messages();
        let request = ChatStreamRequest {
            settings: &settings,
            api_key: None,
            messages: &messages,
            idle_timeout: Duration::from_secs(30),
        };

        let result = stream_chat(&Client::new(), &request, &CancellationToken::new(), |_| {
            false
        })
        .await;
        server.finish().await;

        assert_eq!(result.unwrap(), StreamEnd::Disconnected);
    }
}
