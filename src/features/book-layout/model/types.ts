/** The measurement layer supplies pixels; pagination owns only placement decisions. */
export interface MeasuredUnit {
  id: string;
  blockId: string;
  /** Adjacent units with the same paragraph ID stay together if they fit on one page. */
  paragraphId: string;
  height: number;
  gapBefore: number;
  noteIds: string[];
  breakBefore?: boolean;
  breakAfter?: boolean;
  /** Headings should accompany the following content when the pair fits. */
  keepWithNext?: boolean;
  /** Only images and authored compositions may scale; flowing text never silently shrinks. */
  scalable?: boolean;
  /** Position within free page space, attached to the first unit of an isolated block. */
  verticalPosition?: number;
}

export interface MeasuredNoteLine {
  /** UTF-16 boundaries in the note text; measured wrapping must preserve all characters. */
  start: number;
  end: number;
  height: number;
}

export interface MeasuredNote {
  id: string;
  lines: MeasuredNoteLine[];
}

export interface PageGeometry {
  /** Usable page height after margins, header and page number. */
  height: number;
  gridStep: number;
  /** Soft limit; several references can need more space for their first lines. */
  footnoteFraction: number;
  footnoteGap: number;
  noteGap: number;
}

export interface PlacedUnit {
  unitId: string;
  top: number;
  height: number;
  scale: number;
}

export interface NoteFragment {
  noteId: string;
  startLine: number;
  endLine: number;
  height: number;
  continued: boolean;
  continues: boolean;
}

export interface BookPage {
  units: PlacedUnit[];
  notes: NoteFragment[];
  /** First footnote's top offset, including the separator's reserved space. */
  notesTop: number;
  continuation: boolean;
}
