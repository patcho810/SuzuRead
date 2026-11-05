import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import type { TextRange } from "../../../types/layout";
import { assertNoteRanges } from "./layoutValidation";
import { setBlockType, splitBlock, splitSentence, type EditResult } from "./chapterEdits";

/** Isolate one contiguous selection before promoting it to a heading. */
export function headingFromSelection(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  ranges: TextRange[],
): EditResult {
  const block = chapter.blocks.find((item) => item.id === blockId);
  if (!block || !ranges.length) throw new Error("请先选取标题文字。");
  assertNoteRanges(block, ranges);
  for (let index = 1; index < ranges.length; index++) {
    const before = ranges[index - 1];
    const after = ranges[index];
    const previousIndex = block.sentences.findIndex(
      (sentence) => sentence.id === before.sentence_id,
    );
    if (
      block.sentences[previousIndex + 1]?.id !== after.sentence_id ||
      before.end !== block.sentences[previousIndex].text.length ||
      after.start !== 0
    ) {
      throw new Error("标题需要连续的正文选区。");
    }
  }
  let result = { chapter, editor };
  const first = ranges[0],
    last = ranges[ranges.length - 1];
  const lastSentence = block.sentences.find((sentence) => sentence.id === last.sentence_id)!;
  if (last.end < lastSentence.text.length)
    result = splitSentence(result.chapter, result.editor, blockId, last.sentence_id, last.end);
  let firstId = first.sentence_id;
  let lastId = last.sentence_id;
  if (first.start > 0) {
    result = splitSentence(result.chapter, result.editor, blockId, firstId, first.start);
    const updated = result.chapter.blocks.find((item) => item.id === blockId)!;
    const index = updated.sentences.findIndex((sentence) => sentence.id === firstId);
    firstId = updated.sentences[index + 1].id;
    if (lastId === first.sentence_id) lastId = firstId;
  }
  let target = result.chapter.blocks.find((item) => item.id === blockId)!;
  if (target.sentences[0].id !== firstId) {
    result = splitBlock(result.chapter, result.editor, blockId, firstId);
    target = result.chapter.blocks.find((item) => item.sentences[0]?.id === firstId)!;
  }
  const after =
    target.sentences[target.sentences.findIndex((sentence) => sentence.id === lastId) + 1];
  if (after) result = splitBlock(result.chapter, result.editor, target.id, after.id);
  return setBlockType(result.chapter, result.editor, target.id, "heading");
}
