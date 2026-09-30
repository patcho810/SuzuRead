import { computed, reactive, ref, shallowRef } from "vue";
import type { Chapter, Manifest } from "../../../types/srpkg";
import { emptyEditorState, type EditorState } from "../../../types/editor";
import { loadProject, loadProjectChapter, type ChapterIssue } from "../../../api/project";
import { useTranslateEditor } from "./useTranslateEditor";
import { useTranslatePersistence } from "./useTranslatePersistence";
import { ExportCheckFailed } from "../services/exportErrors";

export { ExportCheckFailed };

/**
 * 页面作用域的翻译会话：负责工程/章节生命周期，并组合编辑与持久化模块。
 * 不使用 Pinia，因为一个编辑页只应拥有一个会话，离开页面即可完整释放其状态。
 */
export function useTranslateSession() {
  const projectId = ref<string | null>(null);
  const manifest = shallowRef<Manifest | null>(null);
  const editor = ref<EditorState>(emptyEditorState());
  const currentChapterFile = ref<string | null>(null);
  const chapter = shallowRef<Chapter | null>(null);
  const chapterLoading = ref(false);
  const saving = ref(false);
  const dirty = ref(false);
  const issues = ref<ChapterIssue[]>([]);
  const errorMsg = ref<string | null>(null);

  const persistence = useTranslatePersistence({
    projectId,
    currentChapterFile,
    chapter,
    editor,
    dirty,
    saving,
    issues,
    errorMsg,
  });
  const editing = useTranslateEditor({
    chapter,
    editor,
    currentChapterFile,
    markDirty: persistence.markDirty,
  });

  const chapters = computed(() => manifest.value?.chapters ?? []);

  async function loadChapterFile(file: string): Promise<void> {
    if (!projectId.value) return;
    if (currentChapterFile.value === file && chapter.value) return;

    await persistence.flushSave();
    if (dirty.value) throw new Error("当前章节保存失败，请重试后切换");
    chapterLoading.value = true;
    try {
      chapter.value = await loadProjectChapter(projectId.value, file);
      currentChapterFile.value = file;
      editing.resetHistory();
    } catch (cause) {
      errorMsg.value = `载入章节失败：${String(cause)}`;
      throw cause;
    } finally {
      chapterLoading.value = false;
    }
  }

  async function open(id: string): Promise<void> {
    if (projectId.value && projectId.value !== id) await persistence.flushSave();
    reset();
    projectId.value = id;
    chapterLoading.value = true;
    try {
      const bundle = await loadProject(id);
      manifest.value = bundle.manifest;
      editor.value = bundle.editor ?? emptyEditorState();
      issues.value = editor.value.lastValidation ?? [];

      const savedChapter = editor.value.currentPosition?.chapterFile;
      const knownFiles = new Set(bundle.manifest.chapters.map((item) => item.file));
      const firstChapter = bundle.manifest.chapters[0]?.file ?? null;
      const target = savedChapter && knownFiles.has(savedChapter) ? savedChapter : firstChapter;
      if (target) await loadChapterFile(target);
    } catch (cause) {
      errorMsg.value = `打开工程失败：${String(cause)}`;
      throw cause;
    } finally {
      chapterLoading.value = false;
    }
  }

  function reset() {
    persistence.cancel();
    projectId.value = null;
    manifest.value = null;
    editor.value = emptyEditorState();
    currentChapterFile.value = null;
    chapter.value = null;
    chapterLoading.value = false;
    saving.value = false;
    dirty.value = false;
    issues.value = [];
    errorMsg.value = null;
    editing.resetHistory();
  }

  // reactive façade 保留页面现有的 session.xxx 调用方式，同时让 refs 在脚本中自动解包。
  return reactive({
    projectId,
    manifest,
    editor,
    currentChapterFile,
    chapter,
    chapterLoading,
    saving,
    dirty,
    issues,
    errorMsg,
    chapters,
    canUndo: editing.canUndo,
    canRedo: editing.canRedo,
    glossary: editing.glossary,
    open,
    loadChapterFile,
    flushSave: persistence.flushSave,
    reset,
    addGlossaryEntry: editing.addGlossaryEntry,
    updateGlossaryEntry: editing.updateGlossaryEntry,
    removeGlossaryEntry: editing.removeGlossaryEntry,
    editSentenceText: editing.editSentenceText,
    injectTranslation: editing.injectTranslation,
    confirmTranslation: editing.confirmTranslation,
    splitSentence: editing.splitSentence,
    mergeSentences: editing.mergeSentences,
    insertSentence: editing.insertSentence,
    deleteSentence: editing.deleteSentence,
    splitBlock: editing.splitBlock,
    mergeBlocks: editing.mergeBlocks,
    insertBlock: editing.insertBlock,
    deleteBlock: editing.deleteBlock,
    setBlockType: editing.setBlockType,
    setBlockReviewNeeded: editing.setBlockReviewNeeded,
    setSentenceReviewNeeded: editing.setSentenceReviewNeeded,
    undo: editing.undo,
    redo: editing.redo,
    save: persistence.save,
    exportProject: persistence.exportProject,
  });
}
