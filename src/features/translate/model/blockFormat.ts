// The paragraph-format dialog edits three things — alignment, heading level, page breaks.
// Everything else on the layout (imported indents, size, font, no-wrap…) is carried through.
import { defaultBlockLayout, isDefaultLayout, type BlockLayout } from "../../../types/layout";

export type PageBreaks = "none" | "before" | "after" | "alone";

export interface FormatChoice {
  align: BlockLayout["align"];
  headingLevel: number | null;
  breaks: PageBreaks;
}

export function formatChoice(layout: BlockLayout | null | undefined): FormatChoice {
  const current = { ...defaultBlockLayout(), ...layout };
  return {
    align: current.align,
    headingLevel: current.heading_level,
    breaks:
      current.page_break_before && current.page_break_after
        ? "alone"
        : current.page_break_before
          ? "before"
          : current.page_break_after
            ? "after"
            : "none",
  };
}

/** The block's layout after applying the dialog's choice; null when nothing is left to store. */
export function applyFormatChoice(
  layout: BlockLayout | null | undefined,
  choice: FormatChoice,
): BlockLayout | null {
  const next: BlockLayout = {
    ...defaultBlockLayout(),
    ...layout,
    align: choice.align,
    heading_level: choice.headingLevel,
    page_break_before: choice.breaks === "before" || choice.breaks === "alone",
    page_break_after: choice.breaks === "after" || choice.breaks === "alone",
  };
  return isDefaultLayout(next) ? null : next;
}
