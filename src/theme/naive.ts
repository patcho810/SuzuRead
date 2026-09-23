import type { GlobalThemeOverrides } from "naive-ui";
import type { ThemePalette } from "./types";

/**
 * 根据任意 ThemePalette 动态计算并生成 Naive UI 的 GlobalThemeOverrides 配置
 * 支持内置主题与自定义导入主题的统一无缝覆盖
 */
export function createNaiveOverrides(palette: ThemePalette): GlobalThemeOverrides {
  const { colors } = palette;

  return {
    common: {
      fontFamily:
        '"Plus Jakarta Sans", "Noto Sans SC", "Microsoft YaHei UI", system-ui, sans-serif',
      fontFamilyMono: '"Inter", ui-monospace, monospace',
      primaryColor: colors.accent,
      primaryColorHover: colors.accentHover,
      primaryColorPressed: colors.accentPressed,
      primaryColorSuppl: colors.accent,
      bodyColor: colors.bg,
      cardColor: colors.surface,
      modalColor: colors.surface,
      popoverColor: colors.surface,
      tableColor: colors.surface,
      inputColor: colors.surface,
      actionColor: colors.surfaceMuted,
      textColorBase: colors.text,
      textColor1: colors.text,
      textColor2: colors.textMuted,
      textColor3: colors.textFaint,
      borderColor: colors.border,
      dividerColor: colors.border,
      borderRadius: "8px",
      borderRadiusSmall: "6px",
    },
    Button: {
      borderRadiusMedium: "8px",
      borderRadiusSmall: "6px",
      borderRadiusLarge: "10px",
      fontWeight: "550",
      textColorPrimary: "#ffffff",
    },
    Card: {
      borderRadius: "12px",
      color: colors.surface,
      borderColor: colors.border,
    },
    Dialog: {
      borderRadius: "14px",
      color: colors.surface,
    },
    Input: {
      borderRadius: "8px",
      color: colors.surface,
      colorFocus: colors.surface,
    },
    Select: {
      peers: {
        InternalSelection: {
          borderRadius: "8px",
          color: colors.surface,
        },
      },
    },
    Progress: {
      fillColor: colors.accent,
      railColor: colors.surfaceMuted,
    },
    Tag: {
      borderRadius: "6px",
      fontWeight: "500",
    },
    Tooltip: {
      borderRadius: "8px",
    },
  };
}
