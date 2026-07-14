//! `srpkg://` 自定义协议 —— 把包内图片安全地喂给前端 `<img>`。
//!
//! 为什么用自定义协议而不是 command：`<img src>` 走不了 invoke，且图片是二进制大流，
//! 走协议由 webview 直接拉取比经 IPC 传 base64 高效得多。
//!
//! URL 形态：`srpkg://localhost/<library_id>/<包内相对路径>`
//! （前端用 `convertFileSrc("<library_id>/<src>", "srpkg")` 生成，见 src/api/asset.ts）。
//! Windows 上实际是 `http://srpkg.localhost/...`，故 host 一律忽略，只解析 path。
//!
//! 安全不变量（与 CLAUDE.md 的安全模型一致）：
//! - 前端只给 `library_id`（服务端生成的 uuid）+ 包内相对路径，拿不到、也传不了文件系统路径。
//! - 包内路径经 `SafeZipReader::read_entry` → `sanitize_entry_name` 校验，杜绝 `..` / 绝对路径逃逸。
//! - library_id 反查内部存储路径走 DB，未知 id 直接 404，问不出任何磁盘信息。

use std::borrow::Cow;

use percent_encoding::percent_decode_str;
use tauri::{
    http::{Request, Response, StatusCode},
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
};

use srpkg_core::SafeZipReader;

use crate::db::packages;
use crate::state::AppState;

/// 自定义协议 scheme 名（对应前端 `convertFileSrc(..., "srpkg")`）。
pub const SCHEME: &str = "srpkg";

/// 协议处理器：异步响应器，内部用 `block_on` 查 DB + 读 zip（协议回调本身是同步上下文）。
pub fn handle_srpkg_request<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let uri = request.uri().clone();

    // 挪到异步 runtime 上跑（DB / 文件读都是 async）。
    tauri::async_runtime::spawn(async move {
        let response = match resolve(&app, uri.path()).await {
            Ok((bytes, content_type)) => Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", content_type)
                // 包内容不可变（同一 library_id 的字节固定），可放心长缓存。
                .header("Cache-Control", "public, max-age=31536000, immutable")
                .body(Cow::Owned(bytes))
                .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR)),
            Err(status) => error_response(status),
        };
        responder.respond(response);
    });
}

/// 空体错误响应（不回显任何路径 / 内部信息）。
fn error_response(status: StatusCode) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .body(Cow::Borrowed(&[][..]))
        .expect("static error response is always valid")
}

/// 解析 URL path → (图片字节, content-type)。任何异常都映射成一个 HTTP 状态码，
/// 不向前端泄露具体原因（避免探测内部存储 / DB 结构）。
async fn resolve<R: Runtime>(
    app: &tauri::AppHandle<R>,
    path: &str,
) -> std::result::Result<(Vec<u8>, &'static str), StatusCode> {
    // 前端用 convertFileSrc("<library_id>/<src>", "srpkg") 生成 URL，它对**整段**
    // filePath 做 encodeURIComponent —— 连中间的 `/` 也编成 `%2F`。所以必须先把整段
    // path percent-decode 回来，才能按字面 `/` 切分。（若某些 webview 未编码 `/`，
    // 解码对字面 `/` 是恒等操作，逻辑同样成立。）
    let trimmed = path.trim_start_matches('/');
    let decoded = percent_decode_str(trimmed)
        .decode_utf8()
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    // 形如 `<library_id>/<entry...>`：library_id 是 uuid（不含 `/`），按第一个 `/`
    // 切开，其余整段作为包内相对路径 entry（entry 内允许含 `/`）。
    // 切片借用 decoded（局部），后面要挪进 spawn_blocking，故各自转 owned。
    let (library_id, entry) = decoded
        .split_once('/')
        .ok_or(StatusCode::BAD_REQUEST)?;
    if library_id.is_empty() || entry.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let library_id = library_id.to_owned();
    let entry = entry.to_owned();

    let state = app.state::<AppState>();

    // library_id → 内部存储路径（未知 id → 404）。
    let file_path = packages::file_path(&state.pool, &library_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let bytes = tokio::fs::read(&file_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    // 读 zip + 取 entry 是 CPU/阻塞活，放 blocking 线程，别占异步 runtime。
    // read_entry 内部对 entry 名做 sanitize（拒 `..` / 绝对路径 / 反斜杠等）。
    let entry_for_read = entry.clone();
    let image_bytes = tauri::async_runtime::spawn_blocking(move || {
        let mut reader = SafeZipReader::open(bytes).map_err(|_| StatusCode::NOT_FOUND)?;
        reader
            .read_entry(&entry_for_read)
            .map_err(|_| StatusCode::FORBIDDEN)? // sanitize 失败 / 超限 → 拒绝
            .ok_or(StatusCode::NOT_FOUND)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    Ok((image_bytes, content_type_for(&entry)))
}

/// 按扩展名猜 content-type（只覆盖包内允许的图片类型；未知回退通用二进制）。
fn content_type_for(entry: &str) -> &'static str {
    let ext = entry
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}
