// 翻译编辑器会话 store（单一数据源）。
//
// 为什么用 Pinia store 而非 composable：编辑器状态跨顶栏 / 左栏（章列表）/ 中栏（正文）
// / 底栏（校验）多个组件共享，store 做单一数据源优于层层 prop 透传（reader 用 composable
// 是因其状态局限单一子树；编辑器更分散）。
//
// 职责边界：内容变更（改原文 / 注译文 / split-merge-insert-delete）全部走 model/chapterEdits.ts
// 的纯函数在内存 Chapter + EditorState 上做，本 store 只负责：持有当前会话状态、把纯函数
// 变更的返回值写回、追踪 dirty、防抖串行化落盘、撤销/重做快照。Rust 侧保持哑读写 + 校验 + 导出。
import { defineStore } from "pinia";
import { computed, ref, shallowRef, toRaw } from "vue";
import type { Chapter, Manifest } from "../types/srpkg";
import {
  emptyEditorState,
  type EditorState,
  type GlossaryEntry,
  type ValidationIssue,
} from "../types/editor";
import * as edits from "../features/translate/model/chapterEdits";
import {
  exportProject as apiExportProject,
  loadProject,
  loadProjectChapter,
  saveEditorState,
  saveProjectChapter,
  type ChapterIssue,
  type ExportResult,
} from "../api/project";

/** 章正文落盘防抖间隔：停手约 800ms 落盘，避免连续编辑高频整章覆盖写。 */
const SAVE_DEBOUNCE_MS = 800;
/** 撤销栈上限，防长会话内存膨胀（每步是整章深拷贝快照）。 */
const UNDO_LIMIT = 100;

/** 撤销/重做快照：整章内容 + 编辑态的深拷贝，配当时的 currentChapterFile。 */
interface Snapshot {
  chapterFile: string;
  chapter: Chapter;
  editor: EditorState;
}

/** 导出被 project_export_check 拦下时抛出的哨兵错误，携带解析出的 issues。 */
export class ExportCheckFailed extends Error {
  constructor(public issues: ValidationIssue[]) {
    super("导出校验未通过");
    this.name = "ExportCheckFailed";
  }
}

/**
 * 从 Rust 抛来的错误里解析导出校验 issues。
 *
 * export_project 校验不过时把 issues 序列化成 `导出校验未通过：[...JSON...]` 塞进 AppError；
 * invoke 把它作为字符串 reject。这里定位末尾的 JSON 数组并解析，解析失败返回 null（非校验错误）。
 */
function parseExportIssues(e: unknown): ValidationIssue[] | null {
  const msg = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
  const start = msg.indexOf("[");
  const end = msg.lastIndexOf("]");
  if (start === -1 || end === -1 || end < start) return null;
  try {
    const parsed = JSON.parse(msg.slice(start, end + 1));
    if (Array.isArray(parsed)) return parsed as ValidationIssue[];
  } catch {
    /* 非 JSON：不是校验错误 */
  }
  return null;
}

export const useTranslateSessionStore = defineStore("translateSession", () => {
  // ---- 会话状态 -------------------------------------------------------------
  const projectId = ref<string | null>(null);
  // manifest / chapter 是大对象且整体替换，用 shallowRef 省深层响应式开销。
  const manifest = shallowRef<Manifest | null>(null);
  const editor = ref<EditorState>(emptyEditorState());
  const currentChapterFile = ref<string | null>(null);
  const chapter = shallowRef<Chapter | null>(null);

  const chapterLoading = ref(false);
  const saving = ref(false);
  const dirty = ref(false);
  // 上次保存 / 校验回填的 issue（底栏 ValidationPanel 展示）。
  const issues = ref<ChapterIssue[]>([]);
  const errorMsg = ref<string | null>(null);

  // ---- IDE 外壳面板开关（编辑器分布式布局，顶栏/侧栏/中栏共读，故放 store） ----------
  // 默认全关：先给干净的单列阅读态，用户按需开左侧术语栏 / 右侧 AI / 历史。
  const showGlossary = ref(false);
  const showAi = ref(false);
  const showHistory = ref(false);

  // ---- 撤销/重做（内存栈，不落盘；Phase E 打磨） ----------------------------
  const undoStack = ref<Snapshot[]>([]);
  const redoStack = ref<Snapshot[]>([]);
  const canUndo = computed(() => undoStack.value.length > 0);
  const canRedo = computed(() => redoStack.value.length > 0);

  // ---- 落盘防抖 + 串行化 -----------------------------------------------------
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  // 串行化：保存进行中时，新的保存请求只置此标志，完成后若为真再存一次（拿最新快照）。
  let pendingSave = false;

  // ---- 派生 -----------------------------------------------------------------
  const chapters = computed(() => manifest.value?.chapters ?? []);
  const isOpen = computed(() => projectId.value !== null && manifest.value !== null);

  /** 某句的编辑态（稀疏，查不到返回 undefined，由组件按需兜底默认）。 */
  function sentenceState(sentenceId: string) {
    return editor.value.sentences[sentenceId];
  }
  /** 某块的编辑态（稀疏）。 */
  function blockState(blockId: string) {
    return editor.value.blocks[blockId];
  }

  // ---- 术语列表（editor sidecar 私有；非章内容，不进撤销栈） -------------------
  //
  // 术语是编辑态而非章内容，故走 markDirty + 现有 debounce save()，不经 apply()（apply 只管
  // 章内容 + 章级撤销快照）。原地改 editor.value.glossary 安全：与 save() 写 lastValidation
  // 同理——「当前」editor 对象在任一时刻都不在撤销/重做栈里（入栈的总是被替换掉的旧对象）。
  const glossary = computed<GlossaryEntry[]>(() => editor.value.glossary);

  /** 生成术语 id（crypto.randomUUID，不复用 deletedIds 语义——术语与内容锚点无关）。 */
  function newGlossaryId(): string {
    return `g-${crypto.randomUUID()}`;
  }

  /** 新增一条术语，返回其 id（供 UI 定位到新建行）。 */
  function addGlossaryEntry(entry?: Partial<Omit<GlossaryEntry, "id">>): string {
    const id = newGlossaryId();
    editor.value.glossary.push({
      id,
      term: entry?.term ?? "",
      reading: entry?.reading ?? null,
      gloss: entry?.gloss ?? "",
      note: entry?.note ?? null,
    });
    markDirty();
    return id;
  }

  /** 改一条术语（按 id 定位；未命中则忽略）。 */
  function updateGlossaryEntry(id: string, patch: Partial<Omit<GlossaryEntry, "id">>): void {
    const idx = editor.value.glossary.findIndex((e) => e.id === id);
    if (idx === -1) return;
    editor.value.glossary[idx] = { ...editor.value.glossary[idx], ...patch };
    markDirty();
  }

  /** 删一条术语（按 id）。 */
  function removeGlossaryEntry(id: string): void {
    const idx = editor.value.glossary.findIndex((e) => e.id === id);
    if (idx === -1) return;
    editor.value.glossary.splice(idx, 1);
    markDirty();
  }

  // ---- 打开工程 / 载入章 -----------------------------------------------------

  /** 打开工程：拉 manifest + editor sidecar，载入续编位置所在章（或首章）。 */
  async function open(id: string): Promise<void> {
    reset();
    projectId.value = id;
    chapterLoading.value = true;
    try {
      const bundle = await loadProject(id);
      manifest.value = bundle.manifest;
      editor.value = bundle.editor ?? emptyEditorState();
      issues.value = editor.value.lastValidation ?? [];

      // 优先续编定位所在章，其次首章。
      const pos = editor.value.currentPosition?.chapterFile;
      const known = new Set(bundle.manifest.chapters.map((c) => c.file));
      const first = bundle.manifest.chapters[0]?.file ?? null;
      const target = pos && known.has(pos) ? pos : first;
      if (target) {
        await loadChapterFile(target);
      }
    } catch (e) {
      errorMsg.value = `打开工程失败：${String(e)}`;
      throw e;
    } finally {
      chapterLoading.value = false;
    }
  }

  /** 切章：先 flush 当前章的待落盘改动，再载新章。清空撤销栈（撤销不跨章）。 */
  async function loadChapterFile(file: string): Promise<void> {
    if (!projectId.value) return;
    if (currentChapterFile.value === file && chapter.value) return;

    await flushSave(); // 切章前把当前章存干净。
    chapterLoading.value = true;
    try {
      const loaded = await loadProjectChapter(projectId.value, file);
      chapter.value = loaded;
      currentChapterFile.value = file;
      undoStack.value = [];
      redoStack.value = [];
    } catch (e) {
      errorMsg.value = `载入章节失败：${String(e)}`;
      throw e;
    } finally {
      chapterLoading.value = false;
    }
  }

  // ---- 变更接线（包 chapterEdits 纯函数） ------------------------------------

  /**
   * 捕获当前状态为快照（引用捕获，不深拷贝）——撤销/重做栈用。
   *
   * 为何无需深拷贝（大章性能）：状态对象一经入栈便不再被原地改动，故引用即安全。依据两条不变量：
   * 1. chapterEdits 全是纯函数——只读入参、返回全新 { chapter, editor }（见 model 头注），
   *    从不改动传入的对象；apply 拿到新对象后整体替换 ref。
   * 2. 唯一的原地改动是 save() 写 `editor.value.lastValidation`，而「当前」对象在任一时刻
   *    都不在栈里——入栈的总是即将被替换掉的旧对象，出栈的一律先移出栈再成为当前。
   *    因此 save() 只会改到「当前」对象，改不到任何栈内条目。
   * 于是省掉每次编辑一次整章 structuredClone（此前 snapshot 与纯函数各拷一遍，共两次）。
   */
  function snapshot(): Snapshot | null {
    if (!chapter.value || !currentChapterFile.value) return null;
    return {
      chapterFile: currentChapterFile.value,
      chapter: chapter.value,
      editor: editor.value,
    };
  }

  /**
   * 施加一次编辑：先把当前状态压入撤销栈，跑纯函数，写回结果，置 dirty，排定防抖保存。
   * fn 抛错（如非法 split offset）则不改状态、不压栈，向上冒泡给 UI 提示。
   */
  function apply(fn: (chapter: Chapter, editor: EditorState) => edits.EditResult): void {
    if (!chapter.value) return;
    const snap = snapshot(); // 引用捕获旧状态；fn 纯函数不改旧对象，故入栈安全（见 snapshot 注）。
    const result = fn(chapter.value, editor.value); // 抛错在此中断，状态不变。
    if (snap) {
      undoStack.value.push(snap);
      if (undoStack.value.length > UNDO_LIMIT) undoStack.value.shift();
      redoStack.value = []; // 新变更清空重做栈。
    }
    chapter.value = result.chapter;
    editor.value = result.editor;
    markDirty();
  }

  // 句级
  function editSentenceText(blockId: string, sentenceId: string, newText: string): void {
    apply((c, e) => edits.editSentenceText(c, e, blockId, sentenceId, newText));
  }
  function injectTranslation(
    blockId: string,
    sentenceId: string,
    text: string,
    translator: "human" | "mt" | "ai" = "human",
  ): void {
    apply((c, e) => edits.injectTranslation(c, e, blockId, sentenceId, text, translator));
  }
  function splitSentence(blockId: string, sentenceId: string, offsetUtf16: number): void {
    apply((c, e) => edits.splitSentence(c, e, blockId, sentenceId, offsetUtf16));
  }
  function mergeSentences(blockId: string, firstId: string, secondId: string): void {
    apply((c, e) => edits.mergeSentences(c, e, blockId, firstId, secondId));
  }
  function insertSentence(blockId: string, afterSentenceId: string | null): void {
    apply((c, e) => edits.insertSentence(c, e, blockId, afterSentenceId));
  }
  function deleteSentence(blockId: string, sentenceId: string): void {
    apply((c, e) => edits.deleteSentence(c, e, blockId, sentenceId));
  }

  // 块级
  function splitBlock(blockId: string, atSentenceId: string): void {
    apply((c, e) => edits.splitBlock(c, e, blockId, atSentenceId));
  }
  function mergeBlocks(firstBlockId: string, secondBlockId: string): void {
    apply((c, e) => edits.mergeBlocks(c, e, firstBlockId, secondBlockId));
  }
  function insertBlock(afterBlockId: string | null, blockType: "paragraph" | "heading" | "note" = "paragraph"): void {
    apply((c, e) => edits.insertBlock(c, e, afterBlockId, blockType));
  }
  function deleteBlock(blockId: string): void {
    apply((c, e) => edits.deleteBlock(c, e, blockId));
  }
  function setBlockType(blockId: string, blockType: "paragraph" | "heading" | "note"): void {
    apply((c, e) => edits.setBlockType(c, e, blockId, blockType));
  }
  function setBlockReviewNeeded(blockId: string, reviewNeeded: boolean): void {
    apply((c, e) => edits.setBlockReviewNeeded(c, e, blockId, reviewNeeded));
  }
  function setSentenceReviewNeeded(blockId: string, sentenceId: string, reviewNeeded: boolean): void {
    apply((c, e) => edits.setSentenceReviewNeeded(c, e, blockId, sentenceId, reviewNeeded));
  }

  // ---- 撤销/重做 -------------------------------------------------------------
  function undo(): void {
    const snap = undoStack.value.pop();
    if (!snap || snap.chapterFile !== currentChapterFile.value) return;
    const cur = snapshot();
    if (cur) redoStack.value.push(cur);
    chapter.value = snap.chapter;
    editor.value = snap.editor;
    markDirty();
  }
  function redo(): void {
    const snap = redoStack.value.pop();
    if (!snap || snap.chapterFile !== currentChapterFile.value) return;
    const cur = snapshot();
    if (cur) undoStack.value.push(cur);
    chapter.value = snap.chapter;
    editor.value = snap.editor;
    markDirty();
  }

  // ---- 落盘（防抖 + 串行化） -------------------------------------------------

  function markDirty(): void {
    dirty.value = true;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      void save();
    }, SAVE_DEBOUNCE_MS);
  }

  /**
   * 立即保存当前章 + editor sidecar。串行化：进行中再调只排队，完成后若期间又脏则再存一次。
   * 章正文先存（拿回 issues），再存 editor（含 lastValidation）。
   */
  async function save(): Promise<void> {
    if (!projectId.value || !currentChapterFile.value || !chapter.value) return;
    if (saving.value) {
      pendingSave = true;
      return;
    }
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    saving.value = true;
    dirty.value = false;
    try {
      const file = currentChapterFile.value;
      const newIssues = await saveProjectChapter(projectId.value, file, chapter.value);
      issues.value = newIssues;
      // 把本章 issue 回填进 editor.lastValidation（只保留本章之外的 + 新的本章 issue）。
      const others = editor.value.lastValidation.filter((i) => i.chapterFile !== file);
      editor.value.lastValidation = [...others, ...newIssues];
      // toRaw：editor 是 deep ref，其 .value 是响应式 Proxy；Tauri invoke 用 structuredClone
      // 序列化入参，而 structuredClone 对任何 Proxy 抛 DataCloneError。传入解包后的原始对象。
      await saveEditorState(projectId.value, toRaw(editor.value));
    } catch (e) {
      errorMsg.value = `保存失败：${String(e)}`;
      dirty.value = true; // 失败保留 dirty，下次仍会尝试。
    } finally {
      saving.value = false;
      if (pendingSave) {
        pendingSave = false;
        await save(); // 期间又有改动，再存一次拿最新快照。
      }
    }
  }

  /** flush：有待落盘改动时立即存干净（切章 / 关闭前调）。 */
  async function flushSave(): Promise<void> {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (dirty.value || saving.value) {
      await save();
    }
  }

  // ---- 导出 -----------------------------------------------------------------

  /**
   * 导出 .srpkg（先 flush 落盘，再走 Rust 重建 + 校验 + 保存选择器）。
   *
   * 导出前的编辑器语义层校验（project_export_check）若不过，Rust 把 issues 塞进
   * AppError 消息里（`导出校验未通过：[...JSON...]`）。这里解析出来回填 issues 供底栏展示，
   * 并抛一个「校验未通过」哨兵错误让 UI 知道是被校验拦下（而非其他失败）。
   */
  async function exportProject(autoImport: boolean): Promise<ExportResult | null> {
    if (!projectId.value) return null;
    await flushSave();
    try {
      return await apiExportProject(projectId.value, autoImport);
    } catch (e) {
      const parsed = parseExportIssues(e);
      if (parsed) {
        issues.value = parsed;
        throw new ExportCheckFailed(parsed);
      }
      throw e;
    }
  }

  // ---- 生命周期 -------------------------------------------------------------

  /** 清空会话（打开新工程 / 离开编辑器前调）。 */
  function reset(): void {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    pendingSave = false;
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
    undoStack.value = [];
    redoStack.value = [];
  }

  return {
    // state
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
    // IDE 外壳面板开关
    showGlossary,
    showAi,
    showHistory,
    // derived
    chapters,
    isOpen,
    canUndo,
    canRedo,
    sentenceState,
    blockState,
    glossary,
    // lifecycle
    open,
    loadChapterFile,
    flushSave,
    reset,
    // 术语
    addGlossaryEntry,
    updateGlossaryEntry,
    removeGlossaryEntry,
    // edits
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
    // undo/redo
    undo,
    redo,
    // persist / export
    save,
    exportProject,
  };
});
