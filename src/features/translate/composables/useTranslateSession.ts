import { computed, reactive, ref, shallowRef, toRaw } from "vue";
import type { Chapter, Manifest } from "../../../types/srpkg";
import { emptyEditorState, type EditorState } from "../../../types/editor";
import { loadProject, loadProjectChapter, type ChapterIssue } from "../../../api/project";
import { useTranslateEditor } from "./useTranslateEditor";
import {
  useTranslatePersistence,
  type TranslatePersistenceServices,
} from "./useTranslatePersistence";
import { ExportCheckFailed } from "../services/exportErrors";

export { ExportCheckFailed };

/**
 * 页面作用域的翻译会话：负责工程/章节生命周期，并组合编辑与持久化模块。
 * 不使用 Pinia，因为一个编辑页只应拥有一个会话，离开页面即可完整释放其状态。
 */
interface SessionServices {
  loadProject: typeof loadProject;
  loadProjectChapter: typeof loadProjectChapter;
  persistence?: TranslatePersistenceServices;
}

export function useTranslateSession(
  services: SessionServices = { loadProject, loadProjectChapter },
) {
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
  let navigationVersion = 0;

  const persistence = useTranslatePersistence(
    {
      projectId,
      currentChapterFile,
      chapter,
      editor,
      dirty,
      saving,
      issues,
      errorMsg,
    },
    services.persistence,
  );
  const editing = useTranslateEditor({
    chapter,
    editor,
    currentChapterFile,
    markDirty: persistence.markDirty,
  });

  const chapters = computed(() => manifest.value?.chapters ?? []);

  async function ensureSaved(): Promise<void> {
    if (!projectId.value || !chapter.value) return;
    await persistence.flushSave();
    if (dirty.value) throw new Error("当前章节保存失败，请重试后切换");
  }

  async function loadAndAdopt(file: string, id: string, version: number): Promise<void> {
    const loaded = await services.loadProjectChapter(id, file);
    if (version !== navigationVersion) return;
    // Edits made while loading still belong to the previous chapter.
    await ensureSaved();
    if (version !== navigationVersion) return;
    chapter.value = loaded;
    currentChapterFile.value = file;
    editing.resetHistory();
  }

  async function loadChapterFile(file: string): Promise<void> {
    const id = projectId.value;
    if (!id) return;
    const version = ++navigationVersion;
    if (currentChapterFile.value === file && chapter.value) {
      chapterLoading.value = false;
      return;
    }
    chapterLoading.value = true;
    try {
      await ensureSaved();
      if (version !== navigationVersion) return;
      await loadAndAdopt(file, id, version);
    } catch (cause) {
      if (version === navigationVersion) {
        errorMsg.value = `载入章节失败：${String(cause)}`;
        throw cause;
      }
    } finally {
      if (version === navigationVersion) chapterLoading.value = false;
    }
  }

  async function open(id: string): Promise<void> {
    const version = ++navigationVersion;
    chapterLoading.value = true;
    try {
      await ensureSaved();
      if (version !== navigationVersion) return;
      if (projectId.value === id && manifest.value && chapter.value) return;
      const bundle = await services.loadProject(id);
      if (version !== navigationVersion) return;

      const savedChapter = bundle.editor?.currentPosition?.chapterFile;
      const knownFiles = new Set(bundle.manifest.chapters.map((item) => item.file));
      const firstChapter = bundle.manifest.chapters[0]?.file ?? null;
      const target = savedChapter && knownFiles.has(savedChapter) ? savedChapter : firstChapter;
      const loaded = target ? await services.loadProjectChapter(id, target) : null;
      if (version !== navigationVersion) return;

      // Keep the previous project available until both loading and saving succeed.
      await ensureSaved();
      if (version !== navigationVersion) return;
      resetState();
      projectId.value = id;
      manifest.value = bundle.manifest;
      editor.value = structuredClone(toRaw(bundle.editor ?? emptyEditorState()));
      issues.value = editor.value.lastValidation ?? [];
      currentChapterFile.value = target;
      chapter.value = loaded;
    } catch (cause) {
      if (version === navigationVersion) {
        errorMsg.value = `打开工程失败：${String(cause)}`;
        throw cause;
      }
    } finally {
      if (version === navigationVersion) chapterLoading.value = false;
    }
  }

  function reset() {
    navigationVersion++;
    resetState();
  }

  function resetState() {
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

  function setPosition(position: { blockId: string; sentenceId: string | null } | null) {
    if (!chapter.value || !currentChapterFile.value || !position) return;
    const block = chapter.value.blocks.find((item) => item.id === position.blockId);
    if (
      !block ||
      (position.sentenceId && !block.sentences.some((item) => item.id === position.sentenceId))
    )
      return;
    const next = { chapterFile: currentChapterFile.value, ...position };
    const previous = editor.value.currentPosition;
    if (
      previous?.chapterFile === next.chapterFile &&
      previous.blockId === next.blockId &&
      previous.sentenceId === next.sentenceId
    )
      return;
    editor.value = { ...toRaw(editor.value), currentPosition: next };
    persistence.markDirty();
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
    setPosition,
    addGlossaryEntry: editing.addGlossaryEntry,
    updateGlossaryEntry: editing.updateGlossaryEntry,
    removeGlossaryEntry: editing.removeGlossaryEntry,
    editSentenceText: editing.editSentenceText,
    editContent: editing.editContent,
    acceptProposal: editing.acceptProposal,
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
