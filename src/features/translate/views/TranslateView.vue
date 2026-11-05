<script setup lang="ts">
// 翻译编辑器主视图。IDE 式外壳：顶栏（收纳章节选择器 + 面板开关）+ 主 grid + 底栏校验。
// 主 grid 列随面板开关动态：[术语栏?] [正文] [AI/历史?]。正文复用阅读页 --reader-* 排版。
// 页面只协调布局、路由和会话；内容编辑与保存不变量由页面作用域 composable/service 负责。
import { computed, h, nextTick, onBeforeUnmount, onMounted, ref, watch, toRaw } from "vue";
import { useRoute, useRouter, onBeforeRouteLeave, onBeforeRouteUpdate } from "vue-router";
import { NSpin, NEmpty, NButton, useMessage, useDialog } from "naive-ui";
import { useTranslateSession, ExportCheckFailed } from "../composables/useTranslateSession";
import { useReadingPalette } from "../../../theme/useReadingPalette";
import { useReadingTypographyStore } from "../../../stores/readingTypography";
import { useAssistantConversation } from "../../assistant/composables/useAssistantConversation";
import { toSentenceRef } from "../../assistant/model/chatRequest";
import ProjectTopbar from "../components/ProjectTopbar.vue";
import TranslationCanvas from "../components/TranslationCanvas.vue";
import LayoutWorkspace from "../components/LayoutWorkspace.vue";
import EditorialWorkflow from "../../workflows/EditorialWorkflow.vue";
import { srpkgAssetUrl } from "../../../api/asset";
import GlossaryManager from "../../glossaries/GlossaryManager.vue";
import { useGlossaries } from "../../glossaries/useGlossaries";
import ValidationPanel from "../components/ValidationPanel.vue";
import ExportProjectDialogContent from "../components/ExportProjectDialogContent.vue";
import { useEditorShortcuts } from "../composables/useEditorShortcuts";
import AiChat from "../../assistant/components/AiChat.vue";
import QueryHistory from "../../assistant/components/QueryHistory.vue";
import type { ChatContext } from "../../../api/ai";
import type { ValidationIssue } from "../../../types/editor";
import { historyLocation } from "../../history/historyLocation";
import { bookForProject, exportBookText, type BookRecord } from "../../../api/books";
import { useBookReadings } from "../../reader/composables/useBookReadings";
import { applyReadingOverrides } from "../../reader/model/readingOverrides";
import { useRuntimeTokenization } from "../../reader/composables/useRuntimeTokenization";
import type { Chapter } from "../../../types/srpkg";
import { reviewQueue } from "../model/reviewQueue";
import { loadProjectChapter } from "../../../api/project";

const props = defineProps<{ projectId: string }>();

const router = useRouter();
const route = useRoute();
const message = useMessage();
const dialog = useDialog();
const session = useTranslateSession();
const book = ref<BookRecord | null>(null);
const glossaries = useGlossaries(computed(() => book.value?.bookId ?? ""));
const enhancedChapter = ref<Chapter | null>(null);
watch(
  () => session.chapter,
  (value) => {
    enhancedChapter.value = value ? structuredClone(toRaw(value)) : null;
  },
  { flush: "sync" },
);
useRuntimeTokenization(
  computed(() => session.manifest),
  enhancedChapter,
  computed(() => book.value?.wordMode ?? "auto"),
);
const readings = useBookReadings(
  computed(() => book.value?.bookId ?? ""),
  (msg) => message.warning(msg),
);
const displayChapter = computed(() =>
  enhancedChapter.value
    ? {
        ...enhancedChapter.value,
        blocks: applyReadingOverrides(
          enhancedChapter.value.blocks,
          enhancedChapter.value.chapter_id,
          {
            corrections: readings.data.value.corrections,
            terms: readings.data.value.terms,
          },
        ),
      }
    : null,
);

// 面板开关只服务当前工作区布局，不属于需要持久化的翻译会话。
const contentMode = ref<"translation" | "layout" | "workflow">("translation");
const previewAssetUrl = (path: string) =>
  book.value ? srpkgAssetUrl(book.value.bookId, path) : "";
function switchContentMode(mode: "translation" | "layout" | "workflow") {
  if (!commitActiveEditor()) return;
  contentMode.value = mode;
}
const showGlossary = ref(false);
const showAi = ref(false);
const showHistory = ref(false);

// 编辑器复用阅读界面的 --r-* 调色板（视觉一致），挂在 .translate-shell 上继承穿透。
const editorVars = useReadingPalette();
// 正文复用阅读页 --reader-* 排版偏好（字号/行距/缩进/段距/页边距），与阅读页共享同一 store。
const typography = useReadingTypographyStore();

// AI 面板的当前句 = 画布里选中的行。从 session.chapter 按 id 现取，已提交的译文会随之更新。
const selection = ref<{ blockId: string; sentenceId: string | null } | null>(null);
const savedSelection = computed(() => {
  const position = session.editor.currentPosition;
  return position?.chapterFile === session.currentChapterFile && position.blockId
    ? { blockId: position.blockId, sentenceId: position.sentenceId }
    : null;
});
function selectContent(value: { blockId: string; sentenceId: string | null } | null) {
  selection.value = value;
  session.setPosition(value);
}
const selectedSentence = computed(() => {
  const current = selection.value;
  const block = session.chapter?.blocks.find((item) => item.id === current?.blockId);
  return block?.sentences.find((item) => item.id === current?.sentenceId) ?? null;
});
const chatContext = computed<ChatContext | null>(() => {
  const manifest = session.manifest;
  if (!manifest) return null;
  return {
    mode: "translating",
    title: manifest.title,
    sourceLang: manifest.source_lang,
    targetLang: manifest.target_lang,
    chapterTitle:
      session.chapters.find((item) => item.file === session.currentChapterFile)?.title ?? null,
    glossary: glossaries.resolved.value.entries.map((entry) => ({
      term: entry.term,
      reading: entry.reading ?? null,
      gloss: entry.gloss,
      note: entry.note ?? null,
    })),
  };
});
const focusRef = computed(() =>
  selectedSentence.value && session.chapter
    ? toSentenceRef(session.chapter.blocks, selectedSentence.value)
    : null,
);
const conversation = useAssistantConversation({
  context: () => chatContext.value,
  focus: () => focusRef.value,
  archive: {
    source: () => ({
      libraryId: null,
      projectId: props.projectId,
      sourceTitle: session.manifest?.title ?? null,
      chapterId: session.chapter?.chapter_id ?? null,
      chapterFile: session.currentChapterFile,
      chapterTitle: chatContext.value?.chapterTitle ?? null,
      blockId: selection.value?.blockId ?? null,
      sentenceId: selection.value?.sentenceId ?? null,
    }),
    onError: (msg) => message.warning(msg),
  },
});

// 请 AI 给翻译建议前先提交正在编辑的译文，让它点评的是最新版本。
function askTranslationAdvice() {
  if (!commitActiveEditor()) return;
  conversation.askFocus();
}

function openAiSettings() {
  void router.push({ name: "settings", query: { section: "ai" } });
}

// 右列是否有内容（AI 或历史任一开）——决定主 grid 是否留出右栏。
const showRight = computed(() => showAi.value || showHistory.value);
const sentenceTotal = computed(
  () => session.chapter?.blocks.reduce((total, block) => total + block.sentences.length, 0) ?? 0,
);
const translatedTotal = computed(
  () =>
    session.chapter?.blocks.reduce(
      (total, block) =>
        total + block.sentences.filter((sentence) => sentence.translation?.text.trim()).length,
      0,
    ) ?? 0,
);
const confirmedTotal = computed(
  () =>
    session.chapter?.blocks
      .flatMap((b) => b.sentences)
      .filter((s) => {
        const state = session.editor.sentences[s.id];
        return (
          s.translation?.text.trim() &&
          state?.translated &&
          !state.reviewNeeded &&
          !state.translationStale
        );
      }).length ?? 0,
);

let openVersion = 0;
async function open() {
  const version = ++openVersion;
  const id = props.projectId;
  // 换工程时旧对话不再适用；同一工程内切章保留对话。
  conversation.clear();
  book.value = null;
  try {
    await session.open(id);
    if (version !== openVersion || session.projectId !== id) return;
    const loadedBook = await bookForProject(id);
    if (version !== openVersion) return;
    book.value = loadedBook;
    await openHistoryLocation();
  } catch {
    // open 内已置 errorMsg；这里补一个用户可见提示。
    if (version === openVersion) message.error(session.errorMsg ?? "打开工程失败");
  }
}

async function openHistoryLocation() {
  const target = historyLocation(route.query);
  if (!target.chapterFile) return;
  if (!session.chapters.some((chapter) => chapter.file === target.chapterFile)) {
    message.warning("原章节已不存在，已打开工程的当前章节。");
    return;
  }
  await session.loadChapterFile(target.chapterFile);
  contentMode.value = "translation";
  await nextTick();
  const block = session.chapter?.blocks.find((item) =>
    target.blockId
      ? item.id === target.blockId
      : item.sentences.some((s) => s.id === target.sentenceId),
  );
  if (
    block &&
    target.sentenceId &&
    block.sentences.some((sentence) => sentence.id === target.sentenceId)
  ) {
    canvasRef.value?.selectSentence(block.id, target.sentenceId);
  }
  const selector = target.sentenceId
    ? `[data-sentence-id="${CSS.escape(target.sentenceId)}"]`
    : target.blockId
      ? `[data-block-id="${CSS.escape(target.blockId)}"]`
      : null;
  if (selector) bodyEl.value?.querySelector(selector)?.scrollIntoView({ block: "center" });
}

// 持久化模块会把落盘失败写入 errorMsg；页面监听后转成用户可见提示。
watch(
  () => session.errorMsg,
  (msg) => {
    if (msg) message.error(msg);
  },
);

async function onSelectChapter(file: string) {
  try {
    if (!commitActiveEditor()) return;
    await session.loadChapterFile(file);
  } catch {
    /* errorMsg watch 已提示 */
  }
}

// 导出确认仍使用全局 dialog，但内容独立成组件，页面只处理导出流程。
const autoImport = ref(false);

function onExport() {
  autoImport.value = false;
  dialog.create({
    title: "导出 .srpkg",
    content: () =>
      h(ExportProjectDialogContent, {
        checked: autoImport.value,
        "onUpdate:checked": (value: boolean) => (autoImport.value = value),
      }),
    positiveText: "导出",
    negativeText: "取消",
    onPositiveClick: () => doExport(autoImport.value),
  });
}

async function doExport(withImport: boolean) {
  try {
    if (!commitActiveEditor()) return false;
    const result = await session.exportProject(withImport);
    if (!result) return; // 用户在保存选择器里取消。
    message.success(`已导出书籍快照 ${result.fileName}`);
  } catch (e) {
    if (e instanceof ExportCheckFailed) {
      // 校验拦下：issues 已回填当前会话，展开底栏面板提示用户。
      panelOpen.value = true;
      message.warning(`导出被校验拦下：${e.issues.length} 个问题待处理`);
    } else {
      message.error(`导出失败：${String(e)}`);
    }
  }
}

// 底栏校验面板展开态（导出被拦时自动展开）。
const panelOpen = ref(false);
const canvasRef = ref<InstanceType<typeof TranslationCanvas> | null>(null);
const layoutRef = ref<InstanceType<typeof LayoutWorkspace> | null>(null);

function commitActiveEditor() {
  if (layoutRef.value && !layoutRef.value.canLeave()) return false;
  canvasRef.value?.commitActive();
  return true;
}
function saveContent() {
  if (commitActiveEditor()) void session.save();
}
function undoContent() {
  if (commitActiveEditor()) session.undo();
}
function redoContent() {
  if (commitActiveEditor()) session.redo();
}

// 跳到某条 issue：先切到其所在章（若不同），再滚动定位到句 / 块 DOM。
async function onJumpIssue(issue: ValidationIssue) {
  if (!commitActiveEditor()) return;
  contentMode.value = "translation";
  if (issue.chapterFile !== session.currentChapterFile) {
    try {
      await session.loadChapterFile(issue.chapterFile);
    } catch {
      return; // errorMsg watch 已提示。
    }
  }
  await nextTick();
  const sel = issue.sentenceId
    ? `[data-sentence-id="${CSS.escape(issue.sentenceId)}"]`
    : `[data-block-id="${CSS.escape(issue.blockId)}"]`;
  const el = bodyEl.value?.querySelector(sel);
  if (el) {
    el.scrollIntoView({ behavior: "smooth", block: "center" });
    el.classList.add("jump-flash");
    setTimeout(() => el.classList.remove("jump-flash"), 1200);
  }
}

async function onBack() {
  if (!commitActiveEditor()) return;
  await session.flushSave();
  if (session.dirty) {
    message.error("保存尚未成功，请重试后离开");
    return;
  }
  router.push({ name: "library" });
}

async function openReading() {
  if (!commitActiveEditor()) return;
  await session.flushSave();
  if (session.dirty) {
    message.error("保存尚未成功，请重试后切换");
    return;
  }
  if (book.value)
    await router.push({
      name: "reader",
      params: { libraryId: book.value.bookId },
      query: {
        chapterId: session.chapter?.chapter_id,
        chapterFile: session.currentChapterFile ?? undefined,
        blockId: selection.value?.blockId,
        sentenceId: selection.value?.sentenceId,
      },
    });
}

useEditorShortcuts({
  undo: undoContent,
  redo: redoContent,
  save: saveContent,
});

onMounted(() => {
  void open();
});
async function flushWorkflowContent() {
  if (!commitActiveEditor()) throw new Error("请先应用原文或排版修改。");
  await session.flushSave();
  if (session.dirty) throw new Error("书籍保存失败，请先重试保存。");
}
async function onExportText(format: "txt" | "markdown", bilingual: boolean) {
  if (!book.value) return;
  try {
    await flushWorkflowContent();
    if (await exportBookText(book.value.bookId, format, bilingual))
      message.success("文字导出已保存。特殊页面构图请使用 srpkg 导出保留。");
  } catch (cause) {
    message.error(String(cause));
  }
}
async function saveBeforeNavigation() {
  if (!commitActiveEditor()) return false;
  await session.flushSave();
  return !session.dirty;
}
onBeforeRouteLeave(saveBeforeNavigation);
onBeforeRouteUpdate(saveBeforeNavigation);

onBeforeUnmount(() => {
  openVersion++;
  // 离开编辑器前 flush 落盘 + 清空会话。
  commitActiveEditor();
  void session.flushSave().finally(() => session.reset());
});

// 路由参数变化（切换到另一个工程）时重开。
watch(
  () => props.projectId,
  (id, prev) => {
    if (id !== prev) void open();
  },
);

const bodyEl = ref<HTMLElement | null>(null);
const findingReview = ref(false);
async function goReview(direction: number) {
  if (findingReview.value || !session.chapter || !session.currentChapterFile) return;
  findingReview.value = true;
  try {
    await flushWorkflowContent();
    const chapterIndex = session.chapters.findIndex(
      (meta) => meta.file === session.currentChapterFile,
    );
    for (let offset = 0; offset < session.chapters.length; offset++) {
      const index = chapterIndex + offset * direction;
      const meta = session.chapters[index];
      if (!meta) break;
      const chapter =
        offset === 0 ? session.chapter : await loadProjectChapter(props.projectId, meta.file);
      const rows = chapter.blocks.flatMap((block) =>
        block.sentences.map((sentence) => sentence.id),
      );
      const current = offset === 0 ? rows.indexOf(selection.value?.sentenceId ?? "") : -1;
      const candidates = reviewQueue(chapter, session.editor).filter(
        (item) =>
          current < 0 ||
          (direction > 0
            ? rows.indexOf(item.sentenceId) > current
            : rows.indexOf(item.sentenceId) < current),
      );
      const next = direction > 0 ? candidates[0] : candidates[candidates.length - 1];
      if (!next) continue;
      await session.loadChapterFile(meta.file);
      contentMode.value = "translation";
      await nextTick();
      canvasRef.value?.selectSentence(next.blockId, next.sentenceId);
      bodyEl.value
        ?.querySelector(`[data-sentence-id="${CSS.escape(next.sentenceId)}"]`)
        ?.scrollIntoView({ block: "center" });
      return;
    }
    message.info(direction > 0 ? "后面没有待复核内容了。" : "前面没有待复核内容了。");
  } catch (cause) {
    message.error(String(cause));
  } finally {
    findingReview.value = false;
  }
}
</script>

<template>
  <div class="translate-shell" :style="editorVars">
    <ProjectTopbar
      v-model:show-glossary="showGlossary"
      v-model:show-ai="showAi"
      v-model:show-history="showHistory"
      :title="session.manifest?.title ?? '翻译工程'"
      :chapters="session.chapters"
      :current-chapter-file="session.currentChapterFile"
      :dirty="session.dirty"
      :saving="session.saving"
      :can-undo="session.canUndo"
      :can-redo="session.canRedo"
      @back="onBack"
      @read="openReading"
      @save="saveContent"
      @undo="undoContent"
      @redo="redoContent"
      @export="onExport"
      @export-text="onExportText"
      @update:current-chapter-file="onSelectChapter"
    />

    <div class="translate-body" :class="{ 'has-glossary': showGlossary, 'has-right': showRight }">
      <GlossaryManager v-if="showGlossary && book" class="ts-glossary" :library-id="book.bookId" />

      <main
        ref="bodyEl"
        class="ts-main"
        :class="{ 'ts-main--layout': contentMode === 'layout' }"
        :style="typography.cssVars"
      >
        <nav class="content-modes" aria-label="编辑内容">
          <button
            :aria-pressed="contentMode === 'translation'"
            @click="switchContentMode('translation')"
          >
            译文编辑
          </button>
          <button :aria-pressed="contentMode === 'layout'" @click="switchContentMode('layout')">
            原文、结构与排版
          </button>
          <button :aria-pressed="contentMode === 'workflow'" @click="switchContentMode('workflow')">
            AI 编辑
          </button>
        </nav>
        <NSpin class="editor-content" :show="session.chapterLoading">
          <template v-if="session.chapter">
            <TranslationCanvas
              v-if="contentMode === 'translation'"
              :key="`${session.projectId}:${session.currentChapterFile}`"
              ref="canvasRef"
              :chapter="displayChapter ?? session.chapter"
              :editor="session.editor"
              :initial-selection="savedSelection"
              :source-lang="session.manifest?.source_lang"
              :target-lang="session.manifest?.target_lang"
              @save-translation="(b, s, t) => session.injectTranslation(b, s, t)"
              @confirm-translation="(b, s) => session.confirmTranslation(b, s)"
              @toggle-sentence-review="
                (b, s, review) => session.setSentenceReviewNeeded(b, s, review)
              "
              @select-sentence="selectContent"
            />
            <LayoutWorkspace
              v-else-if="contentMode === 'layout'"
              ref="layoutRef"
              :key="`${session.projectId}:${session.currentChapterFile}`"
              :chapter="session.chapter"
              :layout-key="JSON.stringify(typography.cssVars)"
              :asset-url="previewAssetUrl"
              :apply-edit="session.editContent"
              :initial-selection="savedSelection"
              @select-sentence="selectContent"
            />
            <EditorialWorkflow
              v-else-if="chatContext && session.currentChapterFile && session.projectId"
              :key="`${session.projectId}:${session.currentChapterFile}`"
              :project-id="session.projectId"
              :chapter-file="session.currentChapterFile"
              :chapter="session.chapter"
              :editor="session.editor"
              :context="chatContext"
              :selected-block-id="selection?.blockId ?? session.chapter.blocks[0]?.id ?? null"
              :accept="session.acceptProposal"
              :flush-content="flushWorkflowContent"
              :asset-url="previewAssetUrl"
              :layout-key="JSON.stringify(typography.cssVars)"
            />
          </template>
          <NEmpty
            v-else-if="!session.chapterLoading"
            description="选择上方章节开始编辑"
            class="ts-empty"
          >
            <template v-if="session.chapters.length === 0" #extra>
              <NButton size="small" @click="onBack">返回书架</NButton>
            </template>
          </NEmpty>
        </NSpin>
      </main>

      <aside v-if="showRight" class="ts-right">
        <AiChat
          v-show="showAi"
          class="ts-right__ai"
          :messages="conversation.messages.value"
          :availability="conversation.availability.value"
          :busy="conversation.busy.value"
          :can-ask="conversation.canAsk.value"
          :focus="focusRef"
          focus-action-label="翻译建议"
          empty-hint="选中左侧一行即设为当前句，点「翻译建议」让 AI 推敲译文；术语表会一并参考。"
          @ask="conversation.askQuestion"
          @ask-focus="askTranslationAdvice"
          @clear-focus="selection = null"
          @stop="conversation.stop"
          @retry="conversation.retry"
          @clear="conversation.clear"
          @close="showAi = false"
          @open-settings="openAiSettings"
        />
        <QueryHistory
          v-show="showHistory"
          class="ts-right__history"
          :items="conversation.queryHistory.value"
        />
      </aside>
    </div>

    <div class="editor-statusbar">
      <button :disabled="findingReview" @click="goReview(-1)">上一处待复核</button>
      <button :disabled="findingReview" @click="goReview(1)">下一处待复核</button>
      <span
        >共 {{ sentenceTotal }} 句 · 未译 {{ sentenceTotal - translatedTotal }} · 待复核
        {{ translatedTotal - confirmedTotal }} · 已确认 {{ confirmedTotal }}</span
      >
      <span>{{
        layoutRef?.hasPendingChanges
          ? "有未应用的原文或排版修改"
          : session.saving
            ? "正在保存"
            : session.dirty
              ? "有未保存更改"
              : "所有更改已保存"
      }}</span>
      <button type="button" @click="panelOpen = !panelOpen">
        {{ session.issues.length ? `${session.issues.length} 个校验提示` : "校验通过" }}
      </button>
    </div>

    <ValidationPanel
      v-model:open="panelOpen"
      :issues="session.issues"
      :current-chapter-file="session.currentChapterFile"
      @jump="onJumpIssue"
    />
  </div>
</template>

<style scoped>
.translate-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--r-bg, #151716);
  color: var(--r-text, #f3f1ea);
}
/* 主区：单列正文，两侧面板按开关插入列。整页只剩「顶栏下」「底栏上」两条横线，
   加上开启的侧栏各一条纵向细线（近色阶分区，对齐阅读页做法）。 */
.translate-body {
  position: relative;
  flex: 1;
  display: grid;
  grid-template-columns: 1fr;
  min-height: 0;
}
.editor-statusbar {
  min-height: 28px;
  display: flex;
  align-items: center;
  gap: 18px;
  border-top: 1px solid var(--r-border);
  padding: 0 14px;
  color: var(--r-text-faint);
  background: var(--r-bar-bg);
  font: 9px var(--font-label);
}
.editor-statusbar span:nth-child(2) {
  margin-left: auto;
}
.editor-statusbar button {
  border: 0;
  padding: 0;
  color: var(--r-text-faint);
  background: transparent;
  cursor: pointer;
}
.editor-statusbar button:hover {
  color: var(--r-accent);
}
.translate-body.has-glossary {
  grid-template-columns: 280px 1fr;
}
.translate-body.has-right {
  grid-template-columns: 1fr 340px;
}
.translate-body.has-glossary.has-right {
  grid-template-columns: 280px 1fr 340px;
}
.ts-glossary {
  min-height: 0;
  border-right: 1px solid var(--r-border, #30332f);
}
.ts-main {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}
.content-modes {
  display: flex;
  gap: 8px;
  padding: 8px 16px;
  border-bottom: 1px solid var(--r-border);
  font: 13px/1.5 var(--font-ui);
}
.content-modes button {
  color: var(--r-text-dim);
  background: transparent;
  border: 1px solid transparent;
  border-radius: 4px;
  padding: 6px 10px;
  cursor: pointer;
}
.content-modes button[aria-pressed="true"] {
  color: var(--r-accent);
  border-color: var(--r-border);
  background: var(--r-panel-bg);
}
.editor-content {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
.ts-main--layout .editor-content {
  overflow: hidden;
}
.ts-main--layout :deep(.n-spin-container),
.ts-main--layout :deep(.n-spin-content) {
  height: 100%;
}
.ts-main :deep(.n-spin-container),
.ts-main :deep(.n-spin-content) {
  min-height: 100%;
}
.ts-empty {
  margin-top: 80px;
}
.ts-right {
  min-width: 0;
  min-height: 0;
  display: grid;
  grid-auto-rows: minmax(0, 1fr);
  border-left: 1px solid var(--r-border, #30332f);
  background: var(--r-panel-bg, #181a19);
}
.ts-right__ai,
.ts-right__history {
  min-height: 0;
}
/* AI + 历史同开时用一条细线分隔上下半区。 */
.ts-right__ai:not([style*="display: none"]) + .ts-right__history {
  border-top: 1px solid var(--r-border, #30332f);
}
/* 跳转定位后短暂高亮命中的句 / 块（flash 类由 onJumpIssue 加/移除，元素在子组件内故 :deep）。 */
.ts-main :deep(.jump-flash) {
  animation: jump-flash 1.2s ease;
}
@keyframes jump-flash {
  0%,
  40% {
    box-shadow: 0 0 0 2px var(--r-accent, #8577e8);
    border-radius: 8px;
  }
  100% {
    box-shadow: 0 0 0 2px transparent;
  }
}

@media (max-width: 1180px) {
  .translate-body,
  .translate-body.has-glossary,
  .translate-body.has-right,
  .translate-body.has-glossary.has-right {
    display: block;
  }
  .ts-main {
    width: 100%;
    height: 100%;
  }
  .ts-glossary,
  .ts-right {
    position: absolute;
    z-index: 5;
    top: 0;
    bottom: 0;
    box-shadow: var(--shadow-md);
  }
  .ts-glossary {
    left: 0;
    width: min(300px, 44vw);
    background: var(--r-panel-bg);
  }
  .ts-right {
    right: 0;
    width: min(340px, 46vw);
  }
}
</style>
