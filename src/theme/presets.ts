import type { ThemePalette } from "./types";

/**
 * 预设浅色主题 (Suzu Light)
 */
export const lightThemePalette: ThemePalette = {
  id: "light",
  name: "浅色 (Suzu Light - 古籍暖纸)",
  isDark: false,
  colors: {
    bg: "#F9F7F2",
    surface: "#FFFFFF",
    surfaceRaised: "#FFFFFF",
    surfaceMuted: "#F0EBE1",
    paper: "#F9F7F2",
    text: "#5D4037",
    textMuted: "#8D6E63",
    textFaint: "#A38D85",
    border: "rgba(93, 64, 55, 0.12)",
    borderStrong: "rgba(93, 64, 55, 0.22)",
    accent: "#E96821",
    accentHover: "#D35400",
    accentPressed: "#BA4A00",
    accentSoft: "rgba(233, 104, 33, 0.12)",
    onAccent: "#FFFFFF",
    danger: "#D32F2F",
    success: "#388E3C",
  },
};

/**
 * 预设深色主题 (Suzu Dark - 深檀夜读)
 */
export const darkThemePalette: ThemePalette = {
  id: "dark",
  name: "深色 (Suzu Dark - 深檀夜读)",
  isDark: true,
  colors: {
    bg: "#1B1714",
    surface: "#241E1A",
    surfaceRaised: "#2C241F",
    surfaceMuted: "#352D26",
    paper: "#1E1915",
    text: "#F2E9DF",
    textMuted: "#C3B5A8",
    textFaint: "#A3958A",
    border: "rgba(242, 233, 223, 0.10)",
    borderStrong: "rgba(242, 233, 223, 0.18)",
    accent: "#F1813D",
    accentHover: "#FDBA74",
    accentPressed: "#EA580C",
    accentSoft: "rgba(241, 129, 61, 0.16)",
    // White on the lighter dark-theme orange is hard to read; use the page's dark brown instead.
    onAccent: "#1B1714",
    danger: "#F87171",
    success: "#4ADE80",
  },
};

/**
 * 内置预设主题注册表
 */
export const BUILTIN_THEMES: Record<string, ThemePalette> = {
  light: lightThemePalette,
  dark: darkThemePalette,
};

/**
 * 根据主题 ID 获取 Palette，如不存在则默认降级返回浅色模式
 */
export function resolveThemePalette(id: string): ThemePalette {
  return BUILTIN_THEMES[id] ?? lightThemePalette;
}
