//! 最小 SSE（`text/event-stream`）解码器，只取 `data:` 字段。
//!
//! 按字节累积、遇 `\n` 切行：`\n` 不会出现在 UTF-8 多字节序列内部，所以跨网络块
//! 切开的汉字会留在缓冲里等下一块补齐。空行派发一个事件；`:` 开头的注释行
//! （keep-alive 心跳）直接丢弃；`event:` / `id:` / `retry:` 字段用不到，也丢弃。

use crate::error::{AppError, Result};

/// 单行上限：正常的 Chat Completions 块只有几百字节。
const MAX_LINE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Default)]
pub(super) struct SseDecoder {
    buffer: Vec<u8>,
    data: Option<String>,
}

impl SseDecoder {
    /// 喂入一个网络块，返回其中已经完整的事件（各事件的 `data` 内容）。
    pub(super) fn push(&mut self, chunk: &[u8]) -> Result<Vec<String>> {
        self.buffer.extend_from_slice(chunk);
        let mut events = Vec::new();
        let mut consumed = 0;
        while let Some(offset) = self.buffer[consumed..]
            .iter()
            .position(|&byte| byte == b'\n')
        {
            let end = consumed + offset;
            let line = strip_cr(&self.buffer[consumed..end]);
            if line.is_empty() {
                events.extend(self.data.take());
            } else {
                append_field(&mut self.data, line);
            }
            consumed = end + 1;
        }
        self.buffer.drain(..consumed);
        if self.buffer.len() > MAX_LINE_BYTES {
            return Err(AppError::Other("服务返回的单行事件数据过大".into()));
        }
        Ok(events)
    }

    /// 流结束时冲出最后一个没有以空行收尾的事件。
    pub(super) fn finish(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.buffer);
        let line = strip_cr(&rest);
        if !line.is_empty() {
            append_field(&mut self.data, line);
        }
        self.data.take()
    }
}

fn strip_cr(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r").unwrap_or(line)
}

fn append_field(data: &mut Option<String>, line: &[u8]) {
    if line.starts_with(b":") {
        return;
    }
    let (name, value) = match line.iter().position(|&byte| byte == b':') {
        Some(colon) => {
            let value = &line[colon + 1..];
            (&line[..colon], value.strip_prefix(b" ").unwrap_or(value))
        }
        None => (line, &b""[..]),
    };
    if name != b"data" {
        return;
    }
    let value = String::from_utf8_lossy(value);
    match data {
        Some(existing) => {
            existing.push('\n');
            existing.push_str(&value);
        }
        None => *data = Some(value.into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STREAM: &str = ": keep-alive\n\ndata: {\"a\":1}\n\nevent: message\nid: 7\ndata: 第一行\ndata: 第二行\n\ndata: [DONE]\n\n";

    #[test]
    fn byte_by_byte_matches_a_whole_chunk() {
        let mut whole = SseDecoder::default();
        let expected = whole.push(STREAM.as_bytes()).unwrap();
        assert_eq!(expected, vec!["{\"a\":1}", "第一行\n第二行", "[DONE]"]);

        let mut split = SseDecoder::default();
        let mut events = Vec::new();
        for byte in STREAM.as_bytes() {
            events.extend(split.push(std::slice::from_ref(byte)).unwrap());
        }
        assert_eq!(events, expected);
    }

    #[test]
    fn handles_crlf_and_a_missing_space_after_the_colon() {
        let mut decoder = SseDecoder::default();
        let events = decoder.push(b"data:{\"x\":true}\r\n\r\n").unwrap();
        assert_eq!(events, vec!["{\"x\":true}"]);
    }

    #[test]
    fn finish_flushes_a_trailing_event_without_a_blank_line() {
        let mut decoder = SseDecoder::default();
        assert!(decoder.push(b"data: tail").unwrap().is_empty());
        assert_eq!(decoder.finish().as_deref(), Some("tail"));
        assert_eq!(decoder.finish(), None);
    }

    #[test]
    fn rejects_an_oversized_line() {
        let mut decoder = SseDecoder::default();
        let huge = vec![b'x'; MAX_LINE_BYTES + 1];
        assert!(decoder.push(&huge).is_err());
    }
}
