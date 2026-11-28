// 浏览器预览入口：用假后端代替 Tauri，再启动真正的应用。
// 用法见同目录 README。URL 参数：route=/library  theme=light|dark
import { installMockBackend } from "./mock";

const params = new URLSearchParams(location.search);
if (params.has("fresh")) localStorage.clear();
const theme = params.get("theme");
if (theme === "light" || theme === "dark") {
  localStorage.setItem("suzuread.settings.theme", theme);
}
installMockBackend();
// 应用用的是 history 路由，先把地址换成目标路由再启动。
history.replaceState(null, "", params.get("route") ?? "/library");
void import("../../src/main");
