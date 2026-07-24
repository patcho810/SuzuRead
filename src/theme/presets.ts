import type { ThemePalette } from "./types";

/**
 * 预设浅色主题 (Suzu Light)
 */
export const lightThemePalette: ThemePalette = {
  id: "light",
  name: "浅色 (Suzu Light)",
  isDark: false,
  colors: {
    bg: "#F9F7F2",
    surface: "#FFFFFF",
    surfaceRaised: "#FFFFFF",
    surfaceMuted: "#F0EBE1",
    paper: "#F9F7F2",
    text: "#5D4037",
    textMuted: "#8D6E63",
    textFaint: "#BCAAA4",
    border: "#E8E0D5",
    borderStrong: "#D7CCC8",
    accent: "#FF8C00",
    accentHover: "#E07B00",
    accentPressed: "#C76500",
    accentSoft: "#FFF3E0",
    danger: "#D32F2F",
    success: "#388E3C",
  },
};

/**
 * 预设深色主题 (Suzu Dark - 现代暗夜深邃风)
 */
export const darkThemePalette: ThemePalette = {
  id: "dark",
  name: "深色 (Suzu Dark)",
  isDark: true,
  colors: {
    bg: "#131417",
    surface: "#1C1E23",
    surfaceRaised: "#242730",
    surfaceMuted: "#2C303A",
    paper: "#181A1F",
    text: "#F3F4F6",
    textMuted: "#9CA3AF",
    textFaint: "#6B7280",
    border: "#2D313A",
    borderStrong: "#3F4452",
    accent: "#F97316",
    accentHover: "#FDBA74",
    accentPressed: "#EA580C",
    accentSoft: "#332219",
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
