import { computed, toRaw, type Ref } from "vue";
import type { Chapter, Translation } from "../../../types/srpkg";
import type { EditorState, GlossaryEntry } from "../../../types/editor";
import * as edits from "../model/chapterEdits";
import { applyContentEdit, type ContentEdit } from "../model/contentEdits";
import { applyProposal, type ProposalEdit } from "../../workflows/model/proposals";
import { useEditHistory, type EditSnapshot } from "../services/editHistory";

const UNDO_LIMIT = 100;

interface TranslateEditorOptions {
  chapter: Ref<Chapter | null>;
  editor: Ref<EditorState>;
  currentChapterFile: Ref<string | null>;
  markDirty: () => void;
}

/**
 * 负责内存中的内容编辑、术语表和撤销/重做。
 * 所有实际变更仍委托给 chapterEdits 纯函数，保存和工程生命周期由其他 composable 处理。
 */
export function useTranslateEditor({
  chapter,
  editor,
  currentChapterFile,
  markDirty,
}: TranslateEditorOptions) {
  const history = useEditHistory(UNDO_LIMIT);

  function snapshot(): EditSnapshot | null {
    if (!chapter.value || !currentChapterFile.value) return null;
    return {
      chapterFile: currentChapterFile.value,
      chapter: chapter.value,
      editor: editor.value,
    };
  }

  function apply(fn: (current: Chapter, currentEditor: EditorState) => edits.EditResult) {
    if (!chapter.value) return;
    const before = snapshot();
    const result = fn(chapter.value, editor.value);
    if (before) history.record(before);
    chapter.value = result.chapter;
    editor.value = result.editor;
    markDirty();
  }

  function editSentenceText(blockId: string, sentenceId: string, newText: string) {
    apply((current, currentEditor) =>
      edits.editSentenceText(current, currentEditor, blockId, sentenceId, newText),
    );
  }

  function injectTranslation(
    blockId: string,
    sentenceId: string,
    text: string,
    translator: Translation["translator"] = "human",
  ) {
    apply((current, currentEditor) =>
      edits.injectTranslation(current, currentEditor, blockId, sentenceId, text, translator),
    );
  }

  function splitSentence(blockId: string, sentenceId: string, offsetUtf16: number) {
    apply((current, currentEditor) =>
      edits.splitSentence(current, currentEditor, blockId, sentenceId, offsetUtf16),
    );
  }

  function mergeSentences(blockId: string, firstId: string, secondId: string) {
    apply((current, currentEditor) =>
      edits.mergeSentences(current, currentEditor, blockId, firstId, secondId),
    );
  }

  function insertSentence(blockId: string, afterSentenceId: string | null) {
    apply((current, currentEditor) =>
      edits.insertSentence(current, currentEditor, blockId, afterSentenceId),
    );
  }

  function deleteSentence(blockId: string, sentenceId: string) {
    apply((current, currentEditor) =>
      edits.deleteSentence(current, currentEditor, blockId, sentenceId),
    );
  }

  function splitBlock(blockId: string, atSentenceId: string) {
    apply((current, currentEditor) =>
      edits.splitBlock(current, currentEditor, blockId, atSentenceId),
    );
  }

  function mergeBlocks(firstBlockId: string, secondBlockId: string) {
    apply((current, currentEditor) =>
      edits.mergeBlocks(current, currentEditor, firstBlockId, secondBlockId),
    );
  }

  function insertBlock(
    afterBlockId: string | null,
    blockType: "paragraph" | "heading" | "note" = "paragraph",
  ) {
    apply((current, currentEditor) =>
      edits.insertBlock(current, currentEditor, afterBlockId, blockType),
    );
  }

  function deleteBlock(blockId: string) {
    apply((current, currentEditor) => edits.deleteBlock(current, currentEditor, blockId));
  }

  function setBlockType(blockId: string, blockType: "paragraph" | "heading" | "note") {
    apply((current, currentEditor) =>
      edits.setBlockType(current, currentEditor, blockId, blockType),
    );
  }

  function setBlockReviewNeeded(blockId: string, reviewNeeded: boolean) {
    apply((current, currentEditor) =>
      edits.setBlockReviewNeeded(current, currentEditor, blockId, reviewNeeded),
    );
  }

  function setSentenceReviewNeeded(blockId: string, sentenceId: string, reviewNeeded: boolean) {
    apply((current, currentEditor) =>
      edits.setSentenceReviewNeeded(current, currentEditor, blockId, sentenceId, reviewNeeded),
    );
  }

  function undo() {
    const previous = history.undo(snapshot(), currentChapterFile.value);
    if (!previous) return;
    restore(previous);
  }

  function confirmTranslation(blockId: string, sentenceId: string) {
    apply((current, currentEditor) =>
      edits.confirmTranslation(current, currentEditor, blockId, sentenceId),
    );
  }

  function redo() {
    const next = history.redo(snapshot(), currentChapterFile.value);
    if (!next) return;
    restore(next);
  }

  function restore(saved: EditSnapshot) {
    chapter.value = toRaw(saved.chapter);
    const currentEditor = toRaw(editor.value);
    // Navigation, validation and legacy glossary maintenance are not content edits.
    editor.value = {
      ...toRaw(saved.editor),
      currentPosition: currentEditor.currentPosition,
      lastValidation: currentEditor.lastValidation,
      glossary: currentEditor.glossary,
    };
    markDirty();
  }

  function addGlossaryEntry(entry?: Partial<Omit<GlossaryEntry, "id">>): string {
    const id = `g-${crypto.randomUUID()}`;
    const added = {
      id,
      term: entry?.term ?? "",
      reading: entry?.reading ?? null,
      gloss: entry?.gloss ?? "",
      note: entry?.note ?? null,
    };
    const current = toRaw(editor.value);
    editor.value = { ...current, glossary: [...current.glossary, added] };
    markDirty();
    return id;
  }

  function updateGlossaryEntry(id: string, patch: Partial<Omit<GlossaryEntry, "id">>) {
    const index = editor.value.glossary.findIndex((entry) => entry.id === id);
    if (index === -1) return;
    const current = toRaw(editor.value);
    editor.value = {
      ...current,
      glossary: current.glossary.map((entry) => (entry.id === id ? { ...entry, ...patch } : entry)),
    };
    markDirty();
  }

  function removeGlossaryEntry(id: string) {
    const index = editor.value.glossary.findIndex((entry) => entry.id === id);
    if (index === -1) return;
    const current = toRaw(editor.value);
    editor.value = { ...current, glossary: current.glossary.filter((entry) => entry.id !== id) };
    markDirty();
  }

  function resetHistory() {
    history.reset();
  }

  return {
    acceptProposal: (blockId: string, expectedBlock: string, proposals: ProposalEdit[]) =>
      apply((current, state) => applyProposal(current, state, blockId, expectedBlock, proposals)),
    editContent: (edit: ContentEdit) =>
      apply((current, state) => applyContentEdit(current, state, edit)),
    canUndo: history.canUndo,
    canRedo: history.canRedo,
    glossary: computed(() => editor.value.glossary),
    editSentenceText,
    injectTranslation,
    splitSentence,
    mergeSentences,
    insertSentence,
    deleteSentence,
    splitBlock,
    mergeBlocks,
    insertBlock,
    deleteBlock,
    setBlockType,
    setBlockReviewNeeded,
    setSentenceReviewNeeded,
    confirmTranslation,
    undo,
    redo,
    addGlossaryEntry,
    updateGlossaryEntry,
    removeGlossaryEntry,
    resetHistory,
  };
}
