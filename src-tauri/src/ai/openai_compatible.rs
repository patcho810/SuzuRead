use std::time::Instant;

use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde_json::{json, Value};

use crate::{
    ai::AiConnectionTestResult,
    db::settings::StoredAiSettings,
    error::{AppError, Result},
};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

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
                message: network_error_message(&error),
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

fn network_error_message(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "连接超时（总超时 30 秒）".into()
    } else if error.is_connect() {
        format!("无法连接到服务：{error}")
    } else {
        format!("请求失败：{error}")
    }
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
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };

    use super::*;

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
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let request = read_request(&mut stream);
            let request_lower = request.to_ascii_lowercase();
            assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
            assert!(request_lower.contains("authorization: bearer test-key"));
            assert!(request.contains(r#""model":"reader-model""#));
            assert!(request.contains(r#""stream":false"#));

            let body = r#"{"id":"chatcmpl-test","model":"reader-model","choices":[{"message":{"role":"assistant","content":"OK"}}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });

        let result = test_connection(
            &Client::new(),
            &StoredAiSettings {
                base_url: format!("http://{address}/v1"),
                model: "reader-model".into(),
                no_auth: false,
            },
            Some("test-key"),
        )
        .await
        .unwrap();

        server.join().unwrap();
        assert!(result.ok);
        assert_eq!(result.http_status, Some(200));
        assert_eq!(result.model.as_deref(), Some("reader-model"));
    }

    fn read_request(stream: &mut std::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut buffer = [0_u8; 2048];
        loop {
            let read = stream.read(&mut buffer).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&buffer[..read]);
            let Some(header_end) = request.windows(4).position(|value| value == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8_lossy(&request[..header_end]);
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.strip_prefix("content-length: ")
                        .or_else(|| line.strip_prefix("Content-Length: "))
                })
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or_default();
            if request.len() >= header_end + 4 + content_length {
                break;
            }
        }
        String::from_utf8(request).unwrap()
    }
}
