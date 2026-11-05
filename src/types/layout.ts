/** Author intent persisted in srpkg. Pixel measurements and page numbers are transient. */
export interface BlockLayout {
  mode: "flow" | "composed";
  page_break_before: boolean;
  page_break_after: boolean;
  align: "start" | "center" | "end";
  /** Fraction of the available vertical space on an isolated page (0…1). */
  vertical_position: number;
  heading_level: number | null;
  lines: LinePosition[];
}

export interface LinePosition {
  sentence_id: string;
  /** Relative baseline-grid row; fractional values allow fine adjustment. */
  row: number;
  inset_em: number;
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
  return {
    mode: "flow",
    page_break_before: false,
    page_break_after: false,
    align: "start",
    vertical_position: 0,
    heading_level: null,
    lines: [],
  };
}
