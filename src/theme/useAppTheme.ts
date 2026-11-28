import { computed, watchEffect } from "vue";
import { darkTheme } from "naive-ui";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "../stores/settings";
import { resolveThemePalette } from "./presets";
import { createNaiveOverrides } from "./naive";
import type { ThemePalette } from "./types";

/**
 * 为什么这样实现 (动态 CSS 变量写入)：
 * 原生 DOM 元素与自定义 Vue 组件依赖 CSS 变量 (`var(--bg)`, `var(--accent)`) 渲染；
 * 当调色板切换时，直接向 `document.documentElement` 动态注入对应的 CSS 变量，
 * 可避免修改全局 Stylesheet 文件，并保证动态导入的第三方主题配置瞬间全域生效。
 */
function applyThemeCssVariables(palette: ThemePalette) {
  const root = document.documentElement;
  root.dataset.theme = palette.id;
  root.style.colorScheme = palette.isDark ? "dark" : "light";

  const { colors } = palette;
  root.style.setProperty("--accent", colors.accent);
  root.style.setProperty("--accent-hover", colors.accentHover);
  root.style.setProperty("--accent-pressed", colors.accentPressed);
  root.style.setProperty("--accent-soft", colors.accentSoft);
  root.style.setProperty("--on-accent", colors.onAccent);
  root.style.setProperty("--bg", colors.bg);
  root.style.setProperty("--surface", colors.surface);
  root.style.setProperty("--surface-raised", colors.surfaceRaised);
  root.style.setProperty("--surface-muted", colors.surfaceMuted);
  root.style.setProperty("--paper", colors.paper);
  root.style.setProperty("--text", colors.text);
  root.style.setProperty("--text-muted", colors.textMuted);
  root.style.setProperty("--text-faint", colors.textFaint);
  root.style.setProperty("--border", colors.border);
  root.style.setProperty("--border-strong", colors.borderStrong);
  root.style.setProperty("--danger", colors.danger);
  root.style.setProperty("--success", colors.success);
}

/**
 * 全局应用主题控制 Composable
 * 架构设计意图：
 * 标准 DOM 元素使用 CSS 变量，而 Naive UI 使用 JS Theme Overrides。
 * 建立统一的 `ThemePalette` 契约，在 `watchEffect` 中单向流同时驱动 CSS 变量与 Naive UI 配置，
 * 确保自研视图与第三方 UI 库在深色/浅色/自定义主题下保持 100% 无色差的原子级同步。
 */
export function useAppTheme() {
  const settingsStore = useSettingsStore();
  const { theme } = storeToRefs(settingsStore);

  /** 当前激活的调色板数据模型 */
  const activePalette = computed<ThemePalette>(() => resolveThemePalette(theme.value));

  /** 是否为暗色调基底 */
  const isDark = computed(() => activePalette.value.isDark);

  /** Naive UI 基础色彩算法基底 (仅当暗色时传入 darkTheme 预设，浅色传 null) */
  const naiveTheme = computed(() => (activePalette.value.isDark ? darkTheme : null));

  /** 由统一 Palette 动态算出的 Naive UI 细粒度 Token 覆盖 */
  const themeOverrides = computed(() => createNaiveOverrides(activePalette.value));

  /** 为什么这样实现：响应式监听调色板切换，实现 CSS 变量的原子同步更新 */
  watchEffect(() => {
    applyThemeCssVariables(activePalette.value);
  });

  return {
    theme,
    isDark,
    activePalette,
    naiveTheme,
    themeOverrides,
    toggleTheme: settingsStore.toggleTheme,
  };
}
