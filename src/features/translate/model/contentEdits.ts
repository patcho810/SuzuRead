import type { BlockLayout, RubyAnnotation, TextRange } from "../../../types/layout";
import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import * as structure from "./chapterEdits";
import * as annotations from "./annotationEdits";
import { headingFromSelection } from "./headingSelection";

/** Serializable, explicit edits shared by controls and reviewable AI proposals. */
export type ContentEdit =
  | { kind: "heading-selection"; blockId: string; ranges: TextRange[] }
  | { kind: "text"; blockId: string; sentenceId: string; text: string }
  | { kind: "line-start"; blockId: string; sentenceId: string; value: boolean }
  | { kind: "block-type"; blockId: string; type: "paragraph" | "heading" | "note" }
  | { kind: "layout"; blockId: string; layout: BlockLayout | null }
  | { kind: "note"; blockId: string; id: string; text: string; ranges: TextRange[] }
  | { kind: "remove-note"; blockId: string; id: string }
  | { kind: "ruby"; blockId: string; sentenceId: string; ruby: RubyAnnotation }
  | { kind: "remove-ruby"; blockId: string; sentenceId: string; id: string }
  | { kind: "split-sentence"; blockId: string; sentenceId: string; offset: number }
  | { kind: "merge-sentences"; blockId: string; firstId: string; secondId: string }
  | { kind: "insert-sentence"; blockId: string; afterId: string | null }
  | { kind: "delete-sentence"; blockId: string; sentenceId: string }
  | { kind: "split-block"; blockId: string; sentenceId: string }
  | { kind: "merge-blocks"; firstId: string; secondId: string }
  | { kind: "insert-block"; afterId: string | null }
  | { kind: "delete-block"; blockId: string };

export function applyContentEdit(
  chapter: Chapter,
  editor: EditorState,
  edit: ContentEdit,
): structure.EditResult {
  switch (edit.kind) {
    case "heading-selection":
      return headingFromSelection(chapter, editor, edit.blockId, edit.ranges);
    case "text":
      return structure.editSentenceText(chapter, editor, edit.blockId, edit.sentenceId, edit.text);
    case "line-start":
      return structure.setSentenceLineStart(
        chapter,
        editor,
        edit.blockId,
        edit.sentenceId,
        edit.value,
      );
    case "block-type":
      return structure.setBlockType(chapter, editor, edit.blockId, edit.type);
    case "layout":
      return annotations.setBlockLayout(chapter, editor, edit.blockId, edit.layout);
    case "note":
      return annotations.saveNote(chapter, editor, edit.blockId, edit);
    case "remove-note":
      return annotations.removeNote(chapter, editor, edit.blockId, edit.id);
    case "ruby":
      return annotations.saveRuby(chapter, editor, edit.blockId, edit.sentenceId, edit.ruby);
    case "remove-ruby":
      return annotations.removeRuby(chapter, editor, edit.blockId, edit.sentenceId, edit.id);
    case "split-sentence":
      return structure.splitSentence(chapter, editor, edit.blockId, edit.sentenceId, edit.offset);
    case "merge-sentences":
      return structure.mergeSentences(chapter, editor, edit.blockId, edit.firstId, edit.secondId);
    case "insert-sentence":
      return structure.insertSentence(chapter, editor, edit.blockId, edit.afterId);
    case "delete-sentence":
      return structure.deleteSentence(chapter, editor, edit.blockId, edit.sentenceId);
    case "split-block":
      return structure.splitBlock(chapter, editor, edit.blockId, edit.sentenceId);
    case "merge-blocks":
      return structure.mergeBlocks(chapter, editor, edit.firstId, edit.secondId);
    case "insert-block":
      return structure.insertBlock(chapter, editor, edit.afterId);
    case "delete-block":
      return structure.deleteBlock(chapter, editor, edit.blockId);
  }
}
