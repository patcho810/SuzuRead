import { computed, ref } from "vue";
import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";

export interface EditSnapshot {
  chapterFile: string;
  chapter: Chapter;
  editor: EditorState;
}

/**
 * 撤销栈只保存不可变快照引用，不主动 clone。
 * chapterEdits 保证返回新对象，因此旧引用入栈后不会再被编辑流程修改。
 */
export function useEditHistory(limit = 100) {
  const undoStack = ref<EditSnapshot[]>([]);
  const redoStack = ref<EditSnapshot[]>([]);
  const canUndo = computed(() => undoStack.value.length > 0);
  const canRedo = computed(() => redoStack.value.length > 0);

  function record(snapshot: EditSnapshot) {
    undoStack.value.push(snapshot);
    if (undoStack.value.length > limit) undoStack.value.shift();
    redoStack.value = [];
  }

  function undo(current: EditSnapshot | null, chapterFile: string | null): EditSnapshot | null {
    const snapshot = undoStack.value.pop();
    if (!snapshot || snapshot.chapterFile !== chapterFile) return null;
    if (current) redoStack.value.push(current);
    return snapshot;
  }

  function redo(current: EditSnapshot | null, chapterFile: string | null): EditSnapshot | null {
    const snapshot = redoStack.value.pop();
    if (!snapshot || snapshot.chapterFile !== chapterFile) return null;
    if (current) undoStack.value.push(current);
    return snapshot;
  }

  function reset() {
    undoStack.value = [];
    redoStack.value = [];
  }

  return { canUndo, canRedo, record, undo, redo, reset };
}
