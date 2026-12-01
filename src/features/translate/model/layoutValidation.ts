import type { BlockLayout, TextRange } from "../../../types/layout";
import type { Block, Chapter } from "../../../types/srpkg";
import { assertTextRange } from "../../book-layout/model/annotations";

export function assertBlockLayout(block: Block, layout: BlockLayout): void {
  if (
    layout.heading_level !== null &&
    (block.type !== "heading" ||
      !Number.isInteger(layout.heading_level) ||
      layout.heading_level < 1 ||
      layout.heading_level > 6)
  ) {
    throw new Error("标题级别仅用于标题段落，可选 1 至 6 级。");
  }
  const lengths: [number | null | undefined, number, number][] = [
    [layout.start_indent, 0, 20],
    [layout.text_indent, -20, 20],
    [layout.end_indent, 0, 20],
    [layout.scale, 0.5, 3],
  ];
  for (const [value, min, max] of lengths) {
    if (value != null && !(Number.isFinite(value) && value >= min && value <= max))
      throw new Error("段落缩进或字号超出允许范围。");
  }
}

/** An existing ID may only be reused when editing that exact annotation. */
export function assertAnnotationId(
  chapter: Chapter,
  id: string,
  owner: { blockId: string; sentenceId?: string; kind: "note" | "ruby" },
): void {
  if (!id.trim()) throw new Error("注释或注音需要有效编号。");
  for (const block of chapter.blocks) {
    if (
      block.notes.some((note) => note.id === id) &&
      !(owner.kind === "note" && owner.blockId === block.id)
    ) {
      throw new Error("注释编号已被占用。");
    }
    for (const sentence of block.sentences) {
      if (
        sentence.ruby?.some((ruby) => ruby.id === id) &&
        !(owner.kind === "ruby" && owner.blockId === block.id && owner.sentenceId === sentence.id)
      ) {
        throw new Error("注音编号已被占用。");
      }
    }
  }
}

export function assertNoteRanges(block: Block, ranges: TextRange[]): void {
  let previousIndex = -1;
  let previousEnd = 0;
  for (const range of ranges) {
    const index = block.sentences.findIndex((sentence) => sentence.id === range.sentence_id);
    if (index < 0) throw new Error("注释对应的文字已不存在。");
    assertTextRange(block.sentences[index], range.start, range.end);
    if (index < previousIndex || (index === previousIndex && range.start < previousEnd)) {
      throw new Error("注释选区需要按原文顺序排列且不能重叠。");
    }
    previousIndex = index;
    previousEnd = range.end;
  }
}
