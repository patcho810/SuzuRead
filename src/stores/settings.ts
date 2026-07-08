// UI 偏好 store。W1 仅骨架（主题），后续与 Rust settings 表打通。
import { defineStore } from "pinia";
import { ref } from "vue";

export type ThemeMode = "light" | "dark";

export const useSettingsStore = defineStore("settings", () => {
  const theme = ref<ThemeMode>("light");

  function toggleTheme() {
    theme.value = theme.value === "dark" ? "light" : "dark";
  }

  return { theme, toggleTheme };
});
