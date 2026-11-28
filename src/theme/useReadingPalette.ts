// 阅读界面调色板（方案 A：整个阅读界面一套主题，随全局 settings.theme 切换）。
//
// 以 --r-* 自定义属性挂在 .reader-shell 上；自定义属性会继承并穿透 scoped 样式，
// 各子组件统一改用 var(--r-*)。dark 一套即主题改造前的原视觉，也是各处 CSS 的 fallback。
//
// 为什么单列成模块：NPopover / NSelect 的内容会被 teleport 到 body，
// .reader-shell 上的变量不会继承过去，那些浮层组件需要各自再绑一份（见 useReadingPalette）。
import { computed } from "vue";
import { useSettingsStore } from "../stores/settings";

export type ReadingPalette = Record<string, string>;

export const READING_PALETTES: Record<"dark" | "light", ReadingPalette> = {
  dark: {
    "--r-bg": "#211B17",
    "--r-bar-bg": "rgba(36, 30, 26, 0.88)",
    "--r-panel-bg": "#2C241F",
    "--r-border": "rgba(242, 233, 223, 0.10)",
    "--r-text": "#F2E9DF",
    "--r-text-strong": "#F7EEE4",
    "--r-text-dim": "#C3B5A8",
    "--r-text-faint": "#A3958A",
    "--r-accent": "#F1813D",
    "--r-token-hover": "rgba(241, 129, 61, 0.18)",
    "--r-rt": "#E59A6E",
    "--r-highlight": "rgba(241, 129, 61, 0.14)",
    "--r-focus": "rgba(232, 196, 120, 0.13)",
    "--r-input-bg": "#26201B",
    "--r-input-border": "rgba(242, 233, 223, 0.15)",
    "--r-bubble-user-bg": "#3A302A",
    "--r-bubble-ai-bg": "rgba(241, 129, 61, 0.16)",
    "--r-bubble-ai-text": "#FFE6D7",
    "--r-chip-bg": "rgba(241, 129, 61, 0.16)",
    "--r-chip-text": "#FFD7BD",
    "--r-placeholder-bg": "#26201B",
    "--r-placeholder-border": "rgba(242, 233, 223, 0.10)",
  },
  light: {
    "--r-bg": "#FBF8F1",
    "--r-bar-bg": "rgba(248, 245, 239, 0.88)",
    "--r-panel-bg": "#F3EEE6",
    "--r-border": "rgba(93, 64, 55, 0.12)",
    "--r-text": "#3B3028",
    "--r-text-strong": "#2F261F",
    "--r-text-dim": "#6E6258",
    "--r-text-faint": "#8C7F73",
    "--r-accent": "#E96821",
    "--r-token-hover": "rgba(233, 104, 33, 0.12)",
    "--r-rt": "#C95718",
    "--r-highlight": "rgba(233, 104, 33, 0.12)",
    "--r-focus": "rgba(214, 168, 72, 0.16)",
    "--r-input-bg": "#FFFDF9",
    "--r-input-border": "rgba(93, 64, 55, 0.18)",
    "--r-bubble-user-bg": "#EAE3D8",
    "--r-bubble-ai-bg": "rgba(233, 104, 33, 0.08)",
    "--r-bubble-ai-text": "#3B3028",
    "--r-chip-bg": "rgba(233, 104, 33, 0.12)",
    "--r-chip-text": "#E96821",
    "--r-placeholder-bg": "#F3EEE6",
    "--r-placeholder-border": "rgba(93, 64, 55, 0.12)",
  },
};

/** 当前主题对应的 --r-* 变量集合，同时供正文容器与 teleport 浮层绑定。 */
export function useReadingPalette() {
  const settings = useSettingsStore();
  return computed(() => READING_PALETTES[settings.theme]);
}
