import { toRaw, type Ref } from "vue";
import {
  exportProject as apiExportProject,
  saveEditorState,
  saveProjectChapter,
  type ExportResult,
} from "../../../api/project";
import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { createSaveQueue } from "../services/saveQueue";
import { ExportCheckFailed, parseExportIssues } from "../services/exportErrors";

const SAVE_DEBOUNCE_MS = 800;
const defaultServices = { saveProjectChapter, saveEditorState, exportProject: apiExportProject };
export type TranslatePersistenceServices = typeof defaultServices;

export interface TranslatePersistenceState {
  projectId: Ref<string | null>;
  currentChapterFile: Ref<string | null>;
  chapter: Ref<Chapter | null>;
  editor: Ref<EditorState>;
  dirty: Ref<boolean>;
  saving: Ref<boolean>;
  errorMsg: Ref<string | null>;
}

/**
 * 负责翻译会话的落盘节流、串行化和导出前置校验。
 * 编辑模块只需要调用 markDirty，不需要知道防抖计时器或 Rust 错误协议。
 */
export function useTranslatePersistence(
  state: TranslatePersistenceState,
  services = defaultServices,
) {
  let generation = 0;
  async function persist(): Promise<void> {
    if (!state.projectId.value || !state.currentChapterFile.value || !state.chapter.value) return;
    const version = generation;
    const projectId = state.projectId.value;
    const chapterFile = state.currentChapterFile.value;
    const isCurrent = () =>
      version === generation &&
      state.projectId.value === projectId &&
      state.currentChapterFile.value === chapterFile;
    state.saving.value = true;
    state.dirty.value = false;
    state.errorMsg.value = null;
    try {
      // Snapshot inside the try: a state that cannot be copied is a failed save to report,
      // not an exception that silently blocks every later save and navigation.
      const chapter = structuredClone(toRaw(state.chapter.value));
      const editor = structuredClone(toRaw(state.editor.value));
      await services.saveProjectChapter(projectId, chapterFile, chapter);
      if (version !== generation) return;
      await services.saveEditorState(projectId, editor);
    } catch (cause) {
      if (isCurrent()) {
        state.errorMsg.value = `保存失败：${String(cause)}`;
        state.dirty.value = true;
      }
    } finally {
      if (version === generation) state.saving.value = false;
    }
  }

  const saveQueue = createSaveQueue(persist, SAVE_DEBOUNCE_MS);

  function markDirty() {
    state.dirty.value = true;
    saveQueue.schedule();
  }

  async function save() {
    await saveQueue.runNow();
  }

  async function flushSave() {
    if (state.dirty.value || state.saving.value) await saveQueue.runNow();
    else await saveQueue.flush();
  }

  async function exportProject(): Promise<ExportResult | null> {
    const projectId = state.projectId.value;
    const version = generation;
    if (!projectId) return null;
    await flushSave();
    if (version !== generation || state.projectId.value !== projectId)
      throw new Error("工程已切换，请在当前工程中重新导出");
    if (state.dirty.value) throw new Error("保存失败，无法导出最新内容，请重试");
    try {
      return await services.exportProject(projectId);
    } catch (cause) {
      const parsed = parseExportIssues(cause);
      if (parsed) throw new ExportCheckFailed(parsed);
      throw cause;
    }
  }

  function cancel() {
    generation++;
    saveQueue.cancel();
  }
  return { markDirty, save, flushSave, exportProject, cancel };
}

export { ExportCheckFailed };
