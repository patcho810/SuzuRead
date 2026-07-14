// 阅读排版偏好 store —— 纯渲染层偏好，对所有书全局生效。
//
// 存的是「读者怎么看」（缩进几格、字距、行距、段距、正文边距），与 .srpkg 包内容无关：
// 包里只标记「这句要不要缩进」(Sentence.indent)，缩进的**具体量**是读者偏好。
//
// 持久化：localStorage（webview 自带，不需要任何 Tauri capability，不碰 store:*/fs:*）。
// 接口刻意与后端解耦——将来若改存 SQLite settings 表，只需替换 load/persist 两处。
import { defineStore } from "pinia";
import { computed, reactive, watch } from "vue";

/// 一组排版数值。单位见各字段注释。
export interface ReaderTypography {
  /** 正文字号（px）。标题按比例放大。 */
  fontSize: number;
  /** 段首缩进（em，相对正文字号）。0 = 不缩进。 */
  indent: number;
  /** 字间距 letter-spacing（em）。 */
  letterSpacing: number;
  /** 行高 line-height（无单位倍数）。 */
  lineHeight: number;
  /** 段间距（px）——相邻块的基础间隔，也是「大留白」(gap_before) 的单位。 */
  paragraphGap: number;
  /** 正文与左右边界的间距（px）。 */
  pagePadding: number;
  /** 当前阅读块高亮开关（跟随续读锚点定位的块）。 */
  highlightCurrentLine: boolean;
}

/// 出厂默认，对齐改动前的视觉（indent 2em / gap 22px / padding 24px / line-height 1.75）。
export const DEFAULT_TYPOGRAPHY: ReaderTypography = {
  fontSize: 24,
  indent: 2,
  letterSpacing: 0,
  lineHeight: 1.75,
  paragraphGap: 22,
  pagePadding: 24,
  highlightCurrentLine: false,
};

/// 数值字段（可用滑块调节的那些）。布尔开关（highlightCurrentLine）不在此列。
export type NumericTypographyKey = Exclude<keyof ReaderTypography, "highlightCurrentLine">;

/// 每项的可调范围与步进，UI（滑块）与「读入时钳制」共用这一份，避免脏值。
export const TYPOGRAPHY_RANGES: Record<
  NumericTypographyKey,
  { min: number; max: number; step: number }
> = {
  fontSize: { min: 14, max: 40, step: 1 },
  indent: { min: 0, max: 4, step: 0.5 },
  letterSpacing: { min: 0, max: 0.3, step: 0.01 },
  lineHeight: { min: 1.4, max: 2.4, step: 0.05 },
  paragraphGap: { min: 4, max: 48, step: 2 },
  pagePadding: { min: 0, max: 96, step: 4 },
};

const STORAGE_KEY = "suzuread.reader.typography";

/// 把任意读入值钳到合法范围；非数值退回默认。持久化数据可能被手改/跨版本，须防脏。
function clamp(key: NumericTypographyKey, value: unknown): number {
  const { min, max } = TYPOGRAPHY_RANGES[key];
  const n = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(n)) return DEFAULT_TYPOGRAPHY[key];
  return Math.min(max, Math.max(min, n));
}

/// 从 localStorage 读入并逐字段钳制；无数据 / 解析失败时用默认。
function load(): ReaderTypography {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_TYPOGRAPHY };
    const parsed = JSON.parse(raw) as Partial<ReaderTypography>;
    return {
      fontSize: clamp("fontSize", parsed.fontSize ?? DEFAULT_TYPOGRAPHY.fontSize),
      indent: clamp("indent", parsed.indent ?? DEFAULT_TYPOGRAPHY.indent),
      letterSpacing: clamp("letterSpacing", parsed.letterSpacing ?? DEFAULT_TYPOGRAPHY.letterSpacing),
      lineHeight: clamp("lineHeight", parsed.lineHeight ?? DEFAULT_TYPOGRAPHY.lineHeight),
      paragraphGap: clamp("paragraphGap", parsed.paragraphGap ?? DEFAULT_TYPOGRAPHY.paragraphGap),
      pagePadding: clamp("pagePadding", parsed.pagePadding ?? DEFAULT_TYPOGRAPHY.pagePadding),
      highlightCurrentLine:
        typeof parsed.highlightCurrentLine === "boolean"
          ? parsed.highlightCurrentLine
          : DEFAULT_TYPOGRAPHY.highlightCurrentLine,
    };
  } catch {
    return { ...DEFAULT_TYPOGRAPHY };
  }
}

export const useReaderTypographyStore = defineStore("readerTypography", () => {
  // reactive 便于滑块 v-model 直接写字段；watch 深监听落盘。
  const prefs = reactive<ReaderTypography>(load());

  watch(
    prefs,
    (value) => {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
      } catch {
        // 隐私模式 / 配额满等——静默降级为「本次会话内有效」，不打断阅读。
      }
    },
    { deep: true },
  );

  /// 供正文容器绑定的 CSS 变量集合。正文样式全部引用这些变量，改偏好即时生效。
  const cssVars = computed(() => ({
    "--reader-font-size": `${prefs.fontSize}px`,
    "--reader-indent": `${prefs.indent}em`,
    "--reader-letter-spacing": `${prefs.letterSpacing}em`,
    "--reader-line-height": String(prefs.lineHeight),
    "--reader-para-gap": `${prefs.paragraphGap}px`,
    "--reader-page-padding": `${prefs.pagePadding}px`,
  }));

  function reset() {
    Object.assign(prefs, DEFAULT_TYPOGRAPHY);
  }

  return { prefs, cssVars, reset };
});
