// 阅读界面调色板（方案 A：整个阅读界面一套主题，随全局 settings.theme 切换）。
//
// 以 --r-* 自定义属性挂在 .reader-shell 上；自定义属性会继承并穿透 scoped 样式，
// 各子组件统一改用 var(--r-*)。dark 一套即主题改造前的原视觉，也是各处 CSS 的 fallback。
//
// 为什么单列成模块：NPopover / NSelect 的内容会被 teleport 到 body，
// .reader-shell 上的变量不会继承过去，那些浮层组件需要各自再绑一份（见 useReaderPalette）。
import { computed } from "vue";
import { useSettingsStore } from "../../stores/settings";

export type ReaderPalette = Record<string, string>;

export const READER_PALETTES: Record<"dark" | "light", ReaderPalette> = {
  dark: {
    "--r-bg": "#151716",
    "--r-bar-bg": "#171918",
    "--r-panel-bg": "#181a19",
    "--r-border": "#30332f",
    "--r-text": "#f3f1ea",
    "--r-text-strong": "#f1efe7",
    "--r-text-dim": "#bebbb1",
    "--r-text-faint": "#8f8c84",
    "--r-accent": "#8577e8",
    "--r-token-hover": "#30265d",
    "--r-rt": "#bbb3ff",
    "--r-highlight": "rgba(120, 110, 200, 0.16)",
    "--r-input-bg": "#262824",
    "--r-input-border": "#505148",
    "--r-bubble-user-bg": "#2d2d2a",
    "--r-bubble-ai-bg": "#251b5b",
    "--r-bubble-ai-text": "#d8d0ff",
    "--r-chip-bg": "#39248b",
    "--r-chip-text": "#dcd6ff",
    "--r-placeholder-bg": "#1d201d",
    "--r-placeholder-border": "#565950",
  },
  light: {
    "--r-bg": "#f7f5ef",
    "--r-bar-bg": "#fbfaf6",
    "--r-panel-bg": "#f2f0e8",
    "--r-border": "#ddd9cd",
    "--r-text": "#2a2a26",
    "--r-text-strong": "#26261f",
    "--r-text-dim": "#5a574d",
    "--r-text-faint": "#8a877c",
    "--r-accent": "#7a6bd8",
    "--r-token-hover": "#e2dcff",
    "--r-rt": "#6a5acd",
    "--r-highlight": "rgba(120, 110, 200, 0.14)",
    "--r-input-bg": "#ffffff",
    "--r-input-border": "#cfccc0",
    "--r-bubble-user-bg": "#e7e4da",
    "--r-bubble-ai-bg": "#e6e1ff",
    "--r-bubble-ai-text": "#3b3170",
    "--r-chip-bg": "#e0d8ff",
    "--r-chip-text": "#3b3170",
    "--r-placeholder-bg": "#ece9df",
    "--r-placeholder-border": "#c8c4b6",
  },
};

/// 当前主题对应的 --r-* 变量集合。用于 .reader-shell 以及 teleport 出去的浮层。
export function useReaderPalette() {
  const settings = useSettingsStore();
  return computed(() => READER_PALETTES[settings.theme]);
}
