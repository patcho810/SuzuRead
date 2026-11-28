/**
 * Author intent persisted in srpkg (spec 2.2). Screen pages are never stored.
 * Older packages may also carry `mode` / `lines` / `vertical_position`; those are ignored.
 */
export interface BlockLayout {
  page_break_before: boolean;
  page_break_after: boolean;
  align: "start" | "center" | "end";
  heading_level: number | null;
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
