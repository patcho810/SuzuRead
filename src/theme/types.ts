/**
 * 主题颜色 Tokens 契约定义
 * 包含所有页面与组件依赖的全局颜色变量，用于支持预设主题与未来自定义导入的主题
 */
export interface ThemeColors {
  bg: string;
  surface: string;
  surfaceRaised: string;
  surfaceMuted: string;
  paper: string;
  text: string;
  textMuted: string;
  textFaint: string;
  border: string;
  borderStrong: string;
  accent: string;
  accentHover: string;
  accentPressed: string;
  accentSoft: string;
  /** Text and icons placed on an accent-filled surface. */
  onAccent: string;
  danger: string;
  success: string;
}

/**
 * 完整的主题调色板数据模型
 */
export interface ThemePalette {
  /** 主题唯一标识符 (如 "light", "dark", 或自定义导入的主题 ID) */
  id: string;
  /** 主题显示名称 (如 "浅色", "深色", "赛博朋克") */
  name: string;
  /** 是否为暗色调基底 (决定 Naive UI 的基础调色模式) */
  isDark: boolean;
  /** 颜色 Token 集合 */
  colors: ThemeColors;
}
