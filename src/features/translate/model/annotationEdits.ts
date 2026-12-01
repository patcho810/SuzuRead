import { toRaw } from "vue";
import type { BlockLayout, RubyAnnotation, TextRange } from "../../../types/layout";
import type { Block, Chapter, Note } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { assertTextRange } from "../../book-layout/model/annotations";
import type { EditResult } from "./chapterEdits";
import { assertAnnotationId, assertBlockLayout, assertNoteRanges } from "./layoutValidation";

function editBlock(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  edit: (block: Block) => void,
): EditResult {
  const next = structuredClone(toRaw(chapter));
  const block = next.blocks.find((item) => item.id === blockId);
  if (!block) throw new Error("目标段落已不存在。");
  edit(block);
  return { chapter: next, editor: structuredClone(toRaw(editor)) };
}

export function setBlockLayout(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  layout: BlockLayout | null,
): EditResult {
  return editBlock(chapter, editor, blockId, (block) => {
    if (layout) assertBlockLayout(block, layout);
    block.layout = layout ? structuredClone(toRaw(layout)) : null;
  });
}

export function saveNote(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  input: { id: string; text: string; ranges: TextRange[] },
): EditResult {
  assertAnnotationId(chapter, input.id, { blockId, kind: "note" });
  return editBlock(chapter, editor, blockId, (block) => {
    if (!input.text.trim() || !input.ranges.length) throw new Error("注释需要正文选区和注释内容。");
    assertNoteRanges(block, input.ranges);
    const note: Note = {
      id: input.id,
      text: input.text,
      ranges: structuredClone(toRaw(input.ranges)),
      anchor: null,
    };
    const index = block.notes.findIndex(
      (item, index) => (item.id ?? `${block.id}-legacy-note-${index}`) === input.id,
    );
    if (index < 0) block.notes.push(note);
    else block.notes[index] = note;
  });
}

export function removeNote(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  noteId: string,
): EditResult {
  return editBlock(chapter, editor, blockId, (block) => {
    block.notes = block.notes.filter(
      (note, index) => (note.id ?? `${block.id}-legacy-note-${index}`) !== noteId,
    );
  });
}

export function saveRuby(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  ruby: RubyAnnotation,
): EditResult {
  assertAnnotationId(chapter, ruby.id, { blockId, sentenceId, kind: "ruby" });
  return editBlock(chapter, editor, blockId, (block) => {
    const sentence = block.sentences.find((item) => item.id === sentenceId);
    if (!sentence) throw new Error("注音对应的文字已不存在。");
    assertTextRange(sentence, ruby.start, ruby.end);
    if (!ruby.text.trim() || [...ruby.text].length > 1000)
      throw new Error("特殊注音需要 1 至 1000 个字符。");
    const others = (sentence.ruby ?? []).filter((item) => item.id !== ruby.id);
    if (others.some((item) => item.start < ruby.end && item.end > ruby.start)) {
      throw new Error("特殊注音的选区不能重叠。");
    }
    const cutsImage = (sentence.inline_images ?? []).some(
      (image) =>
        ruby.start < image.end &&
        image.start < ruby.end &&
        !(ruby.start <= image.start && image.end <= ruby.end),
    );
    if (cutsImage) throw new Error("特殊注音需要完整覆盖行内图片，或避开它。");
    sentence.ruby = [...others, { ...ruby }].sort((a, b) => a.start - b.start);
  });
}

export function removeRuby(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  sentenceId: string,
  rubyId: string,
): EditResult {
  return editBlock(chapter, editor, blockId, (block) => {
    const sentence = block.sentences.find((item) => item.id === sentenceId);
    if (sentence) sentence.ruby = (sentence.ruby ?? []).filter((item) => item.id !== rubyId);
  });
}
