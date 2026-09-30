import { toRaw, type Ref } from "vue";
import {
  exportProject as apiExportProject,
  saveEditorState,
  saveProjectChapter,
  type ChapterIssue,
  type ExportResult,
} from "../../../api/project";
import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { createSaveQueue } from "../services/saveQueue";
import { ExportCheckFailed, parseExportIssues } from "../services/exportErrors";

const SAVE_DEBOUNCE_MS = 800;

export interface TranslatePersistenceState {
  projectId: Ref<string | null>;
  currentChapterFile: Ref<string | null>;
  chapter: Ref<Chapter | null>;
  editor: Ref<EditorState>;
  dirty: Ref<boolean>;
  saving: Ref<boolean>;
  issues: Ref<ChapterIssue[]>;
  errorMsg: Ref<string | null>;
}

/**
 * 负责翻译会话的落盘节流、串行化和导出前置校验。
 * 编辑模块只需要调用 markDirty，不需要知道防抖计时器或 Rust 错误协议。
 */
export function useTranslatePersistence(state: TranslatePersistenceState) {
  async function persist(): Promise<void> {
    if (!state.projectId.value || !state.currentChapterFile.value || !state.chapter.value) return;

    state.saving.value = true;
    state.dirty.value = false;
    try {
      const projectId = state.projectId.value;
      const chapterFile = state.currentChapterFile.value;
      const newIssues = await saveProjectChapter(projectId, chapterFile, state.chapter.value);
      state.issues.value = newIssues;

      // 保存章节后把本章最新校验结果合并回 editor sidecar，供下次打开继续展示。
      const others = state.editor.value.lastValidation.filter(
        (issue) => issue.chapterFile !== chapterFile,
      );
      state.editor.value.lastValidation = [...others, ...newIssues];
      // editor 是 deep ref，toRaw 避免 Tauri invoke 的 structuredClone 遇到 Vue Proxy。
      await saveEditorState(projectId, toRaw(state.editor.value));
    } catch (cause) {
      state.errorMsg.value = `保存失败：${String(cause)}`;
      // 保存失败不能丢掉 dirty 标记，下次 flush 仍需重试。
      state.dirty.value = true;
    } finally {
      state.saving.value = false;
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

  async function exportProject(autoImport: boolean): Promise<ExportResult | null> {
    if (!state.projectId.value) return null;
    await flushSave();
    if (state.dirty.value) throw new Error("保存失败，无法导出最新内容，请重试");
    try {
      return await apiExportProject(state.projectId.value, autoImport);
    } catch (cause) {
      const parsed = parseExportIssues(cause);
      if (parsed) {
        state.issues.value = parsed;
        throw new ExportCheckFailed(parsed);
      }
      throw cause;
    }
  }

  return { markDirty, save, flushSave, exportProject, cancel: saveQueue.cancel };
}

export { ExportCheckFailed };
