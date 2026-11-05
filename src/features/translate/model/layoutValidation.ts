import type { BlockLayout, TextRange } from "../../../types/layout";
import type { Block, Chapter } from "../../../types/srpkg";
import { assertTextRange } from "../../book-layout/model/annotations";

function bounded(value: number, maximum: number): boolean {
  return Number.isFinite(value) && value >= 0 && value <= maximum;
}

export function assertBlockLayout(block: Block, layout: BlockLayout): void {
  if (!bounded(layout.vertical_position, 1)) throw new Error("页面位置应在 0% 至 100% 之间。");
  if (
    layout.heading_level !== null &&
    (block.type !== "heading" ||
      !Number.isInteger(layout.heading_level) ||
      layout.heading_level < 1 ||
      layout.heading_level > 6)
  ) {
    throw new Error("标题级别仅用于标题段落，可选 1 至 6 级。");
  }
  if (layout.mode === "flow" && layout.lines.length) throw new Error("逐行位置仅用于特殊排版。");
  let previousIndex = -1;
  let previousRow = -1;
  for (const line of layout.lines) {
    const index = block.sentences.findIndex((sentence) => sentence.id === line.sentence_id);
    if (index <= previousIndex || (index !== 0 && !block.sentences[index]?.line_start)) {
      throw new Error("排版位置需要按原文顺序指定到每行的开头。");
    }
    if (!bounded(line.row, 1024) || line.row < previousRow || !bounded(line.inset_em, 256)) {
      throw new Error("行位置需依次递增且不超过 1024 格，横向缩进应在 0 至 256 字宽之间。");
    }
    previousIndex = index;
    previousRow = line.row;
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
