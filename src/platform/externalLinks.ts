import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * 平台能力集中在 adapter 中，避免功能组件直接依赖 Tauri。
 * 后续若增加浏览器预览 fallback，只需调整这一处。
 */
export function openExternalUrl(url: string): Promise<void> {
  return openUrl(url);
}
