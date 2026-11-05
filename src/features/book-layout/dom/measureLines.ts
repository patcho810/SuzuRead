import type { SourceSlice } from "./sourceText";
import type { MeasuredNoteLine } from "../model/types";

/** Browser-computed text rows, using real font metrics and Unicode code points. */
function characterRows(node: Text): Array<{ start: number; end: number; top: number }> {
  const range = document.createRange();
  const result = [];
  let offset = 0;
  for (const character of node.data) {
    range.setStart(node, offset);
    range.setEnd(node, offset + character.length);
    const rectangle = range.getBoundingClientRect();
    result.push({ start: offset, end: offset + character.length, top: rectangle.top });
    offset += character.length;
  }
  return result;
}

/** Decorative readings and note numbers are intentionally excluded from source offsets. */
export function measuredSourceRows(element: HTMLElement, slices: SourceSlice[]): SourceSlice[][] {
  const sentences = new Map(slices.map((slice) => [slice.sentence.id, slice.sentence]));
  const rows: SourceSlice[][] = [];
  let previousTop: number | null = null;
  for (const leaf of element.querySelectorAll<HTMLElement>("[data-source-start]")) {
    const text = leaf.firstChild;
    const sentence = sentences.get(leaf.dataset.sentenceId ?? "");
    if (!(text instanceof Text) || !sentence) continue;
    const sourceOffset = Number(leaf.dataset.sourceStart);
    for (const character of characterRows(text)) {
      if (previousTop === null || Math.abs(character.top - previousTop) > 2) {
        rows.push([]);
        previousTop = character.top;
      }
      const row = rows[rows.length - 1];
      const previous = row[row.length - 1];
      const start = sourceOffset + character.start;
      const end = sourceOffset + character.end;
      if (previous?.sentence.id === sentence.id && previous.end === start) previous.end = end;
      else row.push({ sentence, start, end });
    }
  }
  return rows;
}

/** Note and translation text has a single text node and no injected markup. */
export function measuredTextRows(element: HTMLElement): MeasuredNoteLine[] {
  const node = element.firstChild;
  if (!(node instanceof Text) || !node.data.length) return [];
  const lineHeight = Number.parseFloat(getComputedStyle(element).lineHeight);
  const rows: MeasuredNoteLine[] = [];
  let previousTop: number | null = null;
  for (const character of characterRows(node)) {
    if (previousTop === null || Math.abs(character.top - previousTop) > 2) {
      rows.push({ start: character.start, end: character.end, height: lineHeight });
      previousTop = character.top;
    } else rows[rows.length - 1].end = character.end;
  }
  return rows;
}
