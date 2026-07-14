// UI 偏好 store。主题持久化到 localStorage（webview 自带，不碰任何 Tauri capability）；
// 将来若改存 SQLite settings 表，只需替换 load/persist 两处。
import { defineStore } from "pinia";
import { ref, watch } from "vue";

export type ThemeMode = "light" | "dark";

const STORAGE_KEY = "suzuread.settings.theme";

/// 读入已存主题；无数据 / 脏值时默认深色（阅读界面原本就是深色基调）。
function loadTheme(): ThemeMode {
  const raw = localStorage.getItem(STORAGE_KEY);
  return raw === "light" || raw === "dark" ? raw : "dark";
}

export const useSettingsStore = defineStore("settings", () => {
  const theme = ref<ThemeMode>(loadTheme());

  watch(theme, (value) => {
    try {
      localStorage.setItem(STORAGE_KEY, value);
    } catch {
      // 隐私模式 / 配额满——静默降级为本次会话内有效。
    }
  });

  function toggleTheme() {
    theme.value = theme.value === "dark" ? "light" : "dark";
  }

  return { theme, toggleTheme };
});
