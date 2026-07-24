import type { GlobalThemeOverrides } from "naive-ui";

export function createNaiveOverrides(dark: boolean): GlobalThemeOverrides {
  const text = dark ? "#EFEBE9" : "#5D4037";
  const muted = dark ? "#D7CCC8" : "#8D6E63";
  const border = dark ? "#4E3C36" : "#E8E0D5";
  const surface = dark ? "#282420" : "#FFFFFF";
  const soft = dark ? "#38312B" : "#F0EBE1";
  const accent = dark ? "#FF9800" : "#FF8C00";
  const accentHover = dark ? "#FFB74D" : "#E07B00";
  const accentPressed = dark ? "#F57C00" : "#C76500";
  const body = dark ? "#1E1B18" : "#F9F7F2";
  const text3 = dark ? "#A1887F" : "#BCAAA4";

  return {
    common: {
      fontFamily: '"Plus Jakarta Sans", "Noto Sans SC", "Microsoft YaHei UI", system-ui, sans-serif',
      fontFamilyMono: '"Inter", ui-monospace, monospace',
      primaryColor: accent,
      primaryColorHover: accentHover,
      primaryColorPressed: accentPressed,
      primaryColorSuppl: accent,
      bodyColor: body,
      cardColor: surface,
      modalColor: surface,
      popoverColor: surface,
      tableColor: surface,
      inputColor: surface,
      actionColor: soft,
      textColorBase: text,
      textColor1: text,
      textColor2: muted,
      textColor3: text3,
      borderColor: border,
      dividerColor: border,
      borderRadius: "8px",
      borderRadiusSmall: "6px",
    },
    Button: { borderRadiusMedium: "8px", fontWeight: "650" },
    Card: { borderRadius: "12px", color: surface, borderColor: border },
    Dialog: { borderRadius: "14px", color: surface },
    Input: { borderRadius: "8px", color: surface, colorFocus: surface },
    Select: { peers: { InternalSelection: { borderRadius: "8px", color: surface } } },
    Progress: { fillColor: accent, railColor: soft },
    Tag: { borderRadius: "6px" },
    Tooltip: { borderRadius: "7px" },
  };
}
