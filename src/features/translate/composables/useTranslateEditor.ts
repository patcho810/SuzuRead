import { toRaw, type Ref } from "vue";
import type { Chapter, Translation } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import * as edits from "../model/chapterEdits";
import { applyContentEdit, type ContentEdit } from "../model/contentEdits";
import { applyLineActions, type LineAction } from "../model/lineEdits";
import { useEditHistory, type EditSnapshot } from "../services/editHistory";

const UNDO_LIMIT = 100;

interface TranslateEditorOptions {
  chapter: Ref<Chapter | null>;
  editor: Ref<EditorState>;
  currentChapterFile: Ref<string | null>;
  markDirty: () => void;
}

/** In-memory content edits with undo/redo. All changes go through the pure edit model. */
export function useTranslateEditor({
  chapter,
  editor,
  currentChapterFile,
  markDirty,
}: TranslateEditorOptions) {
  const history = useEditHistory(UNDO_LIMIT);

  function snapshot(): EditSnapshot | null {
    if (!chapter.value || !currentChapterFile.value) return null;
    return { chapterFile: currentChapterFile.value, chapter: chapter.value, editor: editor.value };
  }

  /**
   * One undo step. Throws (without changing anything) if the edit is rejected.
   * With `record` false the change joins the previous undo step.
   */
  function apply(fn: (current: Chapter, state: EditorState) => edits.EditResult, record = true) {
    if (!chapter.value) return;
    const before = record ? snapshot() : null;
    const result = fn(chapter.value, editor.value);
    if (before) history.record(before);
    chapter.value = result.chapter;
    editor.value = result.editor;
    markDirty();
  }

  function injectTranslation(
    blockId: string,
    sentenceId: string,
    text: string,
    translator: Translation["translator"] = "human",
  ) {
    apply((current, state) =>
      edits.injectTranslation(current, state, blockId, sentenceId, text, translator),
    );
  }

  /**
   * Fill several sentences at once (an AI draft). `continues` joins this batch to the
   * undo step of the previous one, so a whole draft run is undone in one go.
   */
  function injectTranslations(
    items: Array<{ blockId: string; sentenceId: string; text: string }>,
    translator: Translation["translator"],
    continues = false,
  ) {
    if (!items.length) return;
    apply(
      (current, state) =>
        items.reduce(
          (result, item) =>
            edits.injectTranslation(
              result.chapter,
              result.editor,
              item.blockId,
              item.sentenceId,
              item.text,
              translator,
            ),
          { chapter: current, editor: state },
        ),
      !continues,
    );
  }

  function restore(saved: EditSnapshot) {
    chapter.value = toRaw(saved.chapter);
    // Where the user is working and the book's brief are not content: undo must not touch them.
    // Read them from the raw state: a reactive proxy inside the new state cannot be cloned,
    // which would break every later edit and save.
    const current = toRaw(editor.value);
    editor.value = {
      ...toRaw(saved.editor),
      currentPosition: current.currentPosition,
      translationBrief: current.translationBrief,
    };
    markDirty();
  }

  return {
    canUndo: history.canUndo,
    canRedo: history.canRedo,
    editContent: (edit: ContentEdit) =>
      apply((current, state) => applyContentEdit(current, state, edit)),
    /** Delete, rewrite or promote any number of source lines as one undo step. */
    editLines: (actions: ReadonlyMap<string, LineAction>) =>
      apply((current, state) => applyLineActions(current, state, actions)),
    injectTranslation,
    injectTranslations,
    undo() {
      const previous = history.undo(snapshot(), currentChapterFile.value);
      if (previous) restore(previous);
    },
    redo() {
      const next = history.redo(snapshot(), currentChapterFile.value);
      if (next) restore(next);
    },
    resetHistory: () => history.reset(),
  };
}
