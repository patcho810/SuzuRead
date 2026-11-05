import type { Block, Note, Sentence } from "../../../types/srpkg";
import type { RubyAnnotation, TextRange } from "../../../types/layout";

export interface NumberedNote {
  id: string;
  number: number;
  blockId: string;
  text: string;
  ranges: TextRange[];
}

function legacyRange(block: Block, note: Note): TextRange[] {
  const sentence =
    block.sentences.find((item) => item.id === note.anchor) ??
    block.sentences[block.sentences.length - 1];
  return sentence?.text.length
    ? [{ sentence_id: sentence.id, start: 0, end: sentence.text.length }]
    : [];
}

/** Numbering follows the work's reading order, independent of computed page breaks. */
export function numberedNotes(blocks: Block[]): NumberedNote[] {
  const result: NumberedNote[] = [];
  for (const block of blocks) {
    const sentenceOrder = new Map(block.sentences.map((sentence, index) => [sentence.id, index]));
    const notes = block.notes.map((note, index) => ({
      id: note.id ?? `${block.id}-legacy-note-${index}`,
      number: 0,
      blockId: block.id,
      text: note.text,
      ranges: note.ranges?.length ? note.ranges : legacyRange(block, note),
    }));
    notes.sort((a, b) => {
      const left = a.ranges[a.ranges.length - 1];
      const right = b.ranges[b.ranges.length - 1];
      return (
        (sentenceOrder.get(left?.sentence_id ?? "") ?? Infinity) -
          (sentenceOrder.get(right?.sentence_id ?? "") ?? Infinity) ||
        (left?.end ?? Infinity) - (right?.end ?? Infinity)
      );
    });
    for (const note of notes) result.push({ ...note, number: result.length + 1 });
  }
  return result;
}

export function isTextBoundary(text: string, offset: number): boolean {
  if (!Number.isInteger(offset) || offset < 0 || offset > text.length) return false;
  if (offset === 0 || offset === text.length) return true;
  const previous = text.charCodeAt(offset - 1);
  const next = text.charCodeAt(offset);
  return !(previous >= 0xd800 && previous <= 0xdbff && next >= 0xdc00 && next <= 0xdfff);
}

export function assertTextRange(sentence: Sentence, start: number, end: number): void {
  if (
    start >= end ||
    !isTextBoundary(sentence.text, start) ||
    !isTextBoundary(sentence.text, end)
  ) {
    throw new Error("选区必须覆盖完整字符，并位于当前句内。");
  }
}

/** Preserve annotations strictly outside a changed span. Ambiguous edits require explicit review. */
export function textChange(text: string, replacement: string) {
  let start = 0;
  while (start < text.length && start < replacement.length && text[start] === replacement[start])
    start++;
  while (start > 0 && (!isTextBoundary(text, start) || !isTextBoundary(replacement, start)))
    start--;
  let oldEnd = text.length;
  let newEnd = replacement.length;
  while (oldEnd > start && newEnd > start && text[oldEnd - 1] === replacement[newEnd - 1]) {
    oldEnd--;
    newEnd--;
  }
  while (!isTextBoundary(text, oldEnd) || !isTextBoundary(replacement, newEnd)) {
    oldEnd++;
    newEnd++;
  }
  return { start, oldEnd, delta: replacement.length - text.length };
}

export function shiftRange<T extends Pick<TextRange, "start" | "end">>(
  range: T,
  change: ReturnType<typeof textChange>,
): T {
  if (range.end <= change.start) return { ...range };
  if (range.start >= change.oldEnd) {
    return { ...range, start: range.start + change.delta, end: range.end + change.delta };
  }
  throw new Error("修改涉及已有注释或特殊注音，请先调整或移除对应标记。");
}

export function shiftedRuby(sentence: Sentence, replacement: string): RubyAnnotation[] {
  const change = textChange(sentence.text, replacement);
  return (sentence.ruby ?? []).map((ruby) => shiftRange(ruby, change));
}
