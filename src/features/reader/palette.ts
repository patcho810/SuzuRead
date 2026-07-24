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
    "--r-bg": "#211b17",
    "--r-bar-bg": "#241e1a",
    "--r-panel-bg": "#2c241f",
    "--r-border": "#40352d",
    "--r-text": "#f2e9df",
    "--r-text-strong": "#f7eee4",
    "--r-text-dim": "#c3b5a8",
    "--r-text-faint": "#948579",
    "--r-accent": "#f1813d",
    "--r-token-hover": "#4a2c1d",
    "--r-rt": "#e59a6e",
    "--r-highlight": "rgba(241, 129, 61, 0.13)",
    "--r-input-bg": "#332923",
    "--r-input-border": "#58483c",
    "--r-bubble-user-bg": "#3a302a",
    "--r-bubble-ai-bg": "#4a2c1d",
    "--r-bubble-ai-text": "#ffe6d7",
    "--r-chip-bg": "#4a2c1d",
    "--r-chip-text": "#ffd7bd",
    "--r-placeholder-bg": "#2a231e",
    "--r-placeholder-border": "#58483c",
  },
  light: {
    "--r-bg": "#fbf8f1",
    "--r-bar-bg": "#f8f5ef",
    "--r-panel-bg": "#f3eee6",
    "--r-border": "#ded5ca",
    "--r-text": "#3b3028",
    "--r-text-strong": "#2f261f",
    "--r-text-dim": "#74685e",
    "--r-text-faint": "#9a8d81",
    "--r-accent": "#e96821",
    "--r-token-hover": "#fbe3d3",
    "--r-rt": "#c95718",
    "--r-highlight": "rgba(233, 104, 33, 0.11)",
    "--r-input-bg": "#fffdfa",
    "--r-input-border": "#cbbcad",
    "--r-bubble-user-bg": "#e9e3da",
    "--r-bubble-ai-bg": "#fbe3d3",
    "--r-bubble-ai-text": "#713510",
    "--r-chip-bg": "#fbe3d3",
    "--r-chip-text": "#713510",
    "--r-placeholder-bg": "#eee8df",
    "--r-placeholder-border": "#cbbcad",
  },
};

/// 当前主题对应的 --r-* 变量集合。用于 .reader-shell 以及 teleport 出去的浮层。
export function useReaderPalette() {
  const settings = useSettingsStore();
  return computed(() => READER_PALETTES[settings.theme]);
}
