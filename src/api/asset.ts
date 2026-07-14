// 包内资源（图片等）的 URL 生成。
//
// 走 Rust 端注册的 srpkg:// 自定义协议（见 src-tauri/src/asset.rs）：
// <img src> 无法走 invoke，且图片是二进制大流，由 webview 经协议直接拉取比 IPC 传 base64 高效。
// 前端只提供 library_id + 包内相对路径，拿不到也传不了文件系统路径（安全模型见 CLAUDE.md）。
import { convertFileSrc } from "@tauri-apps/api/core";

/**
 * 生成包内资源的可加载 URL。
 * @param libraryId 书籍在书架中的 id（服务端生成的 uuid）。
 * @param src 包内相对路径（如 `assets/cover.jpg`，来自 ImagePayload.src）。
 *
 * convertFileSrc 会对整段路径做 encodeURIComponent，Rust 侧再 percent-decode。
 * 把 `<library_id>/<src>` 作为一个整体传入，处理器按第一个 `/` 切回两段。
 */
export function srpkgAssetUrl(libraryId: string, src: string): string {
  return convertFileSrc(`${libraryId}/${src}`, "srpkg");
}
