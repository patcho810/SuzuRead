import type { GlobalThemeOverrides } from "naive-ui";
import type { ThemePalette } from "./types";

/**
 * 根据任意 ThemePalette 动态计算并生成 Naive UI 的 GlobalThemeOverrides 配置
 * 支持内置主题与自定义导入主题的统一无缝覆盖
 */
export function createNaiveOverrides(palette: ThemePalette): GlobalThemeOverrides {
  const { colors } = palette;
  // Field outlines use the strong border: the regular one disappears on dark surfaces.
  const fieldBorder = `1px solid ${colors.borderStrong}`;
  // Floating layers get a hairline ring so they separate from a same-coloured panel behind.
  const floatShadow = `0 0 0 1px ${colors.borderStrong}, 0 8px 24px -6px rgba(0, 0, 0, ${palette.isDark ? 0.55 : 0.16})`;
  const handleShadow = `0 0 0 1px ${colors.borderStrong}, 0 1px 3px rgba(0, 0, 0, 0.18)`;

  return {
    common: {
      fontFamily:
        '"Plus Jakarta Sans", "Noto Sans SC", "Microsoft YaHei UI", system-ui, sans-serif',
      fontFamilyMono: 'ui-monospace, "Cascadia Mono", Consolas, monospace',
      primaryColor: colors.accent,
      primaryColorHover: colors.accentHover,
      primaryColorPressed: colors.accentPressed,
      primaryColorSuppl: colors.accent,
      bodyColor: colors.bg,
      cardColor: colors.surface,
      modalColor: colors.surface,
      popoverColor: colors.surfaceRaised,
      tableColor: colors.surface,
      inputColor: colors.surface,
      actionColor: colors.surfaceMuted,
      textColorBase: colors.text,
      textColor1: colors.text,
      textColor2: colors.textMuted,
      textColor3: colors.textFaint,
      placeholderColor: colors.textFaint,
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
      textColorPrimary: colors.onAccent,
      textColorHoverPrimary: colors.onAccent,
      textColorPressedPrimary: colors.onAccent,
      textColorFocusPrimary: colors.onAccent,
      textColorDisabledPrimary: colors.textFaint,
      colorDisabledPrimary: colors.surfaceMuted,
      borderDisabledPrimary: `1px solid ${colors.border}`,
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
      border: fieldBorder,
    },
    Select: {
      peers: {
        InternalSelection: {
          borderRadius: "8px",
          color: colors.surface,
          border: fieldBorder,
        },
      },
    },
    Radio: {
      boxShadow: `inset 0 0 0 1px ${colors.textFaint}`,
      // The picked segment is outlined, not filled, so it does not compete with the primary button.
      buttonColorActive: colors.surface,
      buttonTextColorActive: colors.accent,
    },
    Modal: {
      boxShadow: floatShadow,
    },
    Checkbox: {
      border: `1px solid ${colors.textFaint}`,
      checkMarkColor: colors.onAccent,
    },
    Slider: {
      handleColor: palette.isDark ? colors.text : colors.surface,
      handleBoxShadow: handleShadow,
      railColor: colors.surfaceMuted,
    },
    Popover: {
      boxShadow: floatShadow,
    },
    Dropdown: {
      color: colors.surfaceRaised,
      boxShadow: floatShadow,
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
