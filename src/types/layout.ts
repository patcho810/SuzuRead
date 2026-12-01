/**
 * Author intent persisted in srpkg (spec 2.3). Screen pages are never stored.
 * Older packages may also carry `mode` / `lines` / `vertical_position`; those are ignored.
 * Lengths are relative: `em` = characters, `scale` = multiple of the reader's font size.
 */
export interface BlockLayout {
  page_break_before: boolean;
  page_break_after: boolean;
  align: "start" | "center" | "end";
  heading_level: number | null;
  /** Whole-block indent from the start edge, em. 0..=20. */
  start_indent?: number | null;
  /** First-line indent, em; negative with start_indent = hanging indent. -20..=20. */
  text_indent?: number | null;
  /** Indent from the end edge, em. 0..=20. */
  end_indent?: number | null;
  /** Block font size multiple. 0.5..=3. */
  scale?: number | null;
  font?: FontRole | null;
  /** Keep lines unwrapped (poems, text art); whitespace is preserved either way. */
  no_wrap?: boolean;
}

export type FontRole = "gothic" | "mincho" | "mono";
export type EmphasisStyle = "sesame" | "dot" | "circle" | "double_circle" | "triangle";

/** Inline styling over UTF-16 offsets `[start, end)` of a sentence's text. */
export type InlineMark = { start: number; end: number } & MarkKind;

export type MarkKind =
  | { kind: "bold" | "italic" | "underline" | "strike" | "tcy" | "sup" | "sub" }
  | { kind: "emphasis"; style: EmphasisStyle; filled?: boolean | null }
  | { kind: "size"; scale: number }
  | { kind: "font"; role: FontRole };

/** An inline image shown in place of `text[start..end]`, which stays its textual stand-in. */
export interface InlineImage {
  start: number;
  end: number;
  src: string;
  alt?: string | null;
  width?: number | null;
  height?: number | null;
}

/** A content address that survives resizing and mode switches. */
export interface TextLocation {
  blockId: string | null;
  sentenceId: string | null;
  offset: number;
  noteId?: string | null;
  /** Source offsets are sentence-relative; translation offsets are block-relative. */
  textKind?: "source" | "translation";
}

export interface TextRange {
  sentence_id: string;
  /** UTF-16 offsets into original text, excluding the character at end. */
  start: number;
  end: number;
}

export interface RubyAnnotation {
  id: string;
  start: number;
  end: number;
  text: string;
  style: "above" | "parentheses";
}

export function defaultBlockLayout(): BlockLayout {
  return { page_break_before: false, page_break_after: false, align: "start", heading_level: null };
}

/** True when a layout carries nothing beyond the defaults, over every field. */
export function isDefaultLayout(layout: BlockLayout | null | undefined): boolean {
  if (!layout) return true;
  return (
    !layout.page_break_before &&
    !layout.page_break_after &&
    layout.align === "start" &&
    layout.heading_level == null &&
    layout.start_indent == null &&
    layout.text_indent == null &&
    layout.end_indent == null &&
    layout.scale == null &&
    layout.font == null &&
    !layout.no_wrap
  );
}
