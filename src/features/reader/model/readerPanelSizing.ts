export const READER_PANEL_MIN_WIDTH = 280;
export const READER_PANEL_MAX_WIDTH = 520;
export const READER_PANEL_DEFAULT_WIDTH = 360;
export const READER_PANEL_KEYBOARD_STEP = 16;

/** 将存储值、拖拽值和键盘值统一归一化，保证所有入口使用同一尺寸边界。 */
export function clampReaderPanelWidth(value: unknown): number {
  const numeric = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(numeric)) return READER_PANEL_DEFAULT_WIDTH;
  return Math.min(READER_PANEL_MAX_WIDTH, Math.max(READER_PANEL_MIN_WIDTH, Math.round(numeric)));
}
