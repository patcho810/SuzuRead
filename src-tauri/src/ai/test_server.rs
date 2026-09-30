//! 测试用的一次性本地 HTTP 服务：接受一个连接、读完请求后按脚本写回响应。
//!
//! 服务线程返回收到的原始请求，供断言请求体与鉴权头。

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::Duration,
};

pub(super) struct TestServer {
    pub base_url: String,
    handle: JoinHandle<String>,
}

impl TestServer {
    /// `respond` 拿到已读完请求的连接，负责写回响应。
    pub fn start(respond: impl FnOnce(&mut TcpStream) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request = read_request(&mut stream);
            respond(&mut stream);
            request
        });
        Self {
            base_url: format!("http://{address}/v1"),
            handle,
        }
    }

    /// 等服务线程结束，返回它收到的原始请求。
    ///
    /// 放到阻塞线程上等待：测试多为单线程 runtime，若在这里直接 join，
    /// reqwest 的连接任务就没机会运行，服务端也就等不到客户端断开。
    pub async fn finish(self) -> String {
        tokio::task::spawn_blocking(move || self.handle.join().unwrap())
            .await
            .unwrap()
    }
}

pub(super) fn write_all(stream: &mut TcpStream, bytes: &[u8]) {
    stream.write_all(bytes).unwrap();
    stream.flush().unwrap();
}

/// 写出 SSE 响应头；之后没有 Content-Length，响应体以关闭连接结束。
pub(super) fn write_sse_head(stream: &mut TcpStream) {
    write_all(
        stream,
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
    );
}

pub(super) fn write_json(stream: &mut TcpStream, status: &str, body: &str) {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    stream.flush().unwrap();
}

/// 阻塞到客户端断开（读到 EOF、出错或读超时）。
pub(super) fn wait_for_disconnect(stream: &mut TcpStream) {
    let mut buffer = [0_u8; 256];
    while let Ok(read) = stream.read(&mut buffer) {
        if read == 0 {
            break;
        }
    }
}

fn read_request(stream: &mut TcpStream) -> String {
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
