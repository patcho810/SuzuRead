<script setup lang="ts">
// 翻译编辑器：顶栏 + 逐句对照的编辑区 + （可选）阅读预览或术语 / AI 侧栏 + 底栏。
// 结构调整都从原文右键菜单进入；所有改动经纯函数编辑模型，可撤销。
import { computed, h, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter, onBeforeRouteLeave, onBeforeRouteUpdate } from "vue-router";
import { NDropdown, NEmpty, NSpin, NTabPane, NTabs, useDialog, useMessage } from "naive-ui";
import type { DropdownOption } from "naive-ui";
import { useTranslateSession, ExportCheckFailed } from "../composables/useTranslateSession";
import { useEditorShortcuts } from "../composables/useEditorShortcuts";
import { useReadingPalette } from "../../../theme/useReadingPalette";
import { useEditorPrefsStore } from "../../../stores/editorPrefs";
import { useAssistantConversation } from "../../assistant/composables/useAssistantConversation";
import { toSentenceRef } from "../../assistant/model/chatRequest";
import AiChat from "../../assistant/components/AiChat.vue";
import GlossaryManager from "../../glossaries/GlossaryManager.vue";
import { useGlossaries } from "../../glossaries/useGlossaries";
import ProjectTopbar, {
  type AiMenuKey,
  type ProjectMenuKey,
} from "../components/ProjectTopbar.vue";
import TranslationCanvas, { type RowSelection } from "../components/TranslationCanvas.vue";
import PreviewPane from "../components/PreviewPane.vue";
import SourceTextDialog from "../components/SourceTextDialog.vue";
import BlockFormatDialog from "../components/BlockFormatDialog.vue";
import AnnotationEditor from "../components/AnnotationEditor.vue";
import DraftDialog from "../components/DraftDialog.vue";
import StructureDialog from "../components/StructureDialog.vue";
import { useAiDraft } from "../composables/useAiDraft";
import type { LineAction } from "../model/lineEdits";
import {
  buildSourceMenu,
  menuAction,
  type AnnotationDraft,
  type SourceTarget,
} from "../model/sourceMenu";
import type { ContentEdit } from "../model/contentEdits";
import type { BlockLayout } from "../../../types/layout";
import type { ChatContext } from "../../../api/ai";
import type { ChapterIssue } from "../../../api/project";
import { srpkgAssetUrl } from "../../../api/asset";
import { bookForProject, exportBookText, type BookRecord } from "../../../api/books";
import { historyLocation } from "../../history/historyLocation";
import { useCloseGuard } from "../../../composables/closeGuards";

const props = defineProps<{ projectId: string }>();
const router = useRouter();
const route = useRoute();
const message = useMessage();
const dialog = useDialog();
const session = useTranslateSession();
const book = ref<BookRecord | null>(null);
const glossaries = useGlossaries(computed(() => book.value?.bookId ?? ""));
const palette = useReadingPalette();
const editorPrefs = useEditorPrefsStore();
const canvas = ref<InstanceType<typeof TranslationCanvas> | null>(null);

/** Only one companion pane at a time: the reading preview needs the width. */
const side = ref<"none" | "preview" | "panel">("none");
const panelTab = ref<"glossary" | "ai">("glossary");
const selection = ref<RowSelection | null>(null);
const assetUrl = (path: string) => (book.value ? srpkgAssetUrl(book.value.bookId, path) : "");

// ---- Selection, AI context ----

const savedSelection = computed(() => {
  const position = session.editor.currentPosition;
  return position?.chapterFile === session.currentChapterFile && position.blockId
    ? { blockId: position.blockId, sentenceId: position.sentenceId }
    : null;
});
function onSelect(value: RowSelection | null) {
  selection.value = value;
  session.setPosition(value);
}
const selectedSentence = computed(() => {
  const block = session.chapter?.blocks.find((item) => item.id === selection.value?.blockId);
  return block?.sentences.find((item) => item.id === selection.value?.sentenceId) ?? null;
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
});

const sentenceTotal = computed(
  () => session.chapter?.blocks.reduce((sum, block) => sum + block.sentences.length, 0) ?? 0,
);
const translatedTotal = computed(
  () =>
    session.chapter?.blocks.reduce(
      (sum, block) => sum + block.sentences.filter((s) => s.translation?.text.trim()).length,
      0,
    ) ?? 0,
);

// ---- Editing ----

/** Apply an edit; a rejected edit (e.g. it would cut through a note) is explained, not thrown. */
function edit(change: ContentEdit) {
  canvas.value?.commitActive();
  try {
    session.editContent(change);
  } catch (cause) {
    message.warning(cause instanceof Error ? cause.message : String(cause));
  }
}

const menu = ref<{ target: SourceTarget; x: number; y: number; options: DropdownOption[] } | null>(
  null,
);
const textDialog = ref<{ blockId: string; sentenceId: string; text: string } | null>(null);
const formatBlockId = ref<string | null>(null);
const annotation = ref<{ blockId: string; draft: AnnotationDraft } | null>(null);
const formatBlock = computed(
  () => session.chapter?.blocks.find((block) => block.id === formatBlockId.value) ?? null,
);
const annotationBlock = computed(
  () => session.chapter?.blocks.find((block) => block.id === annotation.value?.blockId) ?? null,
);

function openMenu(target: SourceTarget, x: number, y: number) {
  if (!session.chapter) return;
  menu.value = { target, x, y, options: buildSourceMenu(session.chapter, target) };
}

function onMenuSelect(key: string) {
  const target = menu.value?.target;
  menu.value = null;
  if (!target || !session.chapter) return;
  const action = menuAction(session.chapter, target, key);
  if (!action) return;
  if ("edit" in action) edit(action.edit);
  else if ("annotation" in action)
    annotation.value = { blockId: target.blockId, draft: action.annotation };
  else if (action.dialog === "format") formatBlockId.value = target.blockId;
  else {
    const block = session.chapter.blocks.find((item) => item.id === target.blockId);
    const sentence = block?.sentences.find((item) => item.id === target.sentenceId);
    if (sentence) textDialog.value = { ...target, text: sentence.text };
  }
}

/** A click on a note marker in the source opens that note. */
function editNote(blockId: string, noteId: string) {
  const block = session.chapter?.blocks.find((item) => item.id === blockId);
  const note = block?.notes.find(
    (item, index) => (item.id ?? `${blockId}-legacy-note-${index}`) === noteId,
  );
  if (note)
    annotation.value = {
      blockId,
      draft: { kind: "note", id: noteId, ranges: note.ranges ?? [], text: note.text },
    };
}

function saveText(text: string) {
  const target = textDialog.value;
  textDialog.value = null;
  if (target) edit({ kind: "text", blockId: target.blockId, sentenceId: target.sentenceId, text });
}

function saveFormat(layout: BlockLayout | null) {
  const blockId = formatBlockId.value;
  formatBlockId.value = null;
  if (blockId) edit({ kind: "layout", blockId, layout });
}

function saveAnnotation(change: ContentEdit) {
  annotation.value = null;
  edit(change);
}

// ---- AI tools: draft and structure ----

const aiDialog = ref<"draft" | "structure" | null>(null);
const draft = useAiDraft({
  chapter: () => session.chapter,
  options: () => ({
    sourceLang: session.manifest?.source_lang ?? "",
    targetLang: session.manifest?.target_lang ?? "",
    title: session.manifest?.title ?? null,
    brief: session.editor.translationBrief ?? "",
    glossary: chatContext.value?.glossary ?? [],
  }),
  apply: (items, continues) => session.injectTranslations(items, "ai", continues),
});

function openAi(key: AiMenuKey) {
  if (!session.chapter) return;
  canvas.value?.commitActive();
  draft.reset();
  aiDialog.value = key;
}

function applyStructure(actions: Map<string, LineAction>) {
  aiDialog.value = null;
  try {
    session.editLines(actions);
    message.success(`已整理 ${actions.size} 行，可用 Ctrl+Z 一次撤销`);
  } catch (cause) {
    message.warning(cause instanceof Error ? cause.message : String(cause));
  }
}

// ---- Navigation, saving, export ----

/** Save pending work; false when it could not be saved and the user should stay. */
async function settle(): Promise<boolean> {
  canvas.value?.commitActive();
  await session.flushSave();
  if (session.dirty) message.error("保存尚未成功，请重试");
  return !session.dirty;
}

/**
 * Leaving the page: save first. If saving keeps failing the user decides —
 * a failed save must never trap them on this page.
 */
async function confirmLeave(): Promise<boolean> {
  canvas.value?.commitActive();
  await session.flushSave();
  if (!session.dirty) return true;
  return new Promise((resolve) => {
    dialog.warning({
      title: "修改未能保存",
      content: `${session.errorMsg ?? "保存失败"}。留在这里可以重试；离开会丢失尚未保存的修改。`,
      positiveText: "留在这里",
      negativeText: "放弃修改并离开",
      onPositiveClick: () => resolve(false),
      onNegativeClick: () => {
        session.reset();
        resolve(true);
      },
      onClose: () => resolve(false),
      onMaskClick: () => resolve(false),
      onEsc: () => resolve(false),
    });
  });
}

async function selectChapter(file: string) {
  canvas.value?.commitActive();
  try {
    await session.loadChapterFile(file);
  } catch {
    /* errorMsg watcher reports it */
  }
}

async function goToSentence(
  chapterFile: string,
  blockId: string | null,
  sentenceId: string | null,
) {
  if (chapterFile !== session.currentChapterFile) await selectChapter(chapterFile);
  await nextTick();
  const block = session.chapter?.blocks.find((item) =>
    sentenceId ? item.sentences.some((s) => s.id === sentenceId) : item.id === blockId,
  );
  const sentence = block?.sentences.find((s) => s.id === sentenceId) ?? block?.sentences[0];
  if (block && sentence) {
    canvas.value?.selectSentence(block.id, sentence.id);
    await nextTick();
    canvas.value?.scrollToSelection("center");
  }
}

function showExportIssues(issues: ChapterIssue[]) {
  const instance = dialog.warning({
    title: `导出前需要处理 ${issues.length} 个问题`,
    content: () =>
      h(
        "ul",
        { class: "export-issues" },
        issues.map((issue) =>
          h("li", [
            h("span", issue.message),
            h(
              "button",
              {
                type: "button",
                onClick: () => {
                  instance.destroy();
                  void goToSentence(issue.chapterFile, issue.blockId, issue.sentenceId);
                },
              },
              "定位",
            ),
          ]),
        ),
      ),
    positiveText: "知道了",
  });
}

async function onMenu(key: ProjectMenuKey) {
  if (key === "undo" || key === "redo") {
    // Batches of a running draft join one undo step; undoing in between would split it.
    if (draft.state.phase === "running") return;
    canvas.value?.commitActive();
    session[key]();
    return;
  }
  if (!(await settle())) return;
  if (key === "read") {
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
    return;
  }
  try {
    if (key === "export-srpkg") {
      const result = await session.exportProject();
      if (result) message.success(`已导出 ${result.fileName}`);
    } else if (book.value) {
      const markdown = key === "export-md-bilingual";
      if (
        await exportBookText(book.value.bookId, markdown ? "markdown" : "txt", key !== "export-txt")
      )
        message.success("已导出");
    }
  } catch (cause) {
    if (cause instanceof ExportCheckFailed) showExportIssues(cause.issues);
    else message.error(`导出失败：${String(cause)}`);
  }
}

useEditorShortcuts({
  undo: () => void onMenu("undo"),
  redo: () => void onMenu("redo"),
  save: () => {
    canvas.value?.commitActive();
    void session.save();
  },
});

watch(
  () => session.errorMsg,
  (msg) => msg && message.error(msg),
);

async function open() {
  conversation.clear();
  book.value = null;
  try {
    await session.open(props.projectId);
    book.value = await bookForProject(props.projectId);
  } catch {
    message.error(session.errorMsg ?? "打开失败");
    return;
  }
  // Deep link from the reader ("编辑译文") or the lookup history.
  const target = historyLocation(route.query);
  if (!target.chapterFile) return;
  if (!session.chapters.some((chapter) => chapter.file === target.chapterFile)) {
    message.warning("原章节已不存在，已打开上次编辑的位置。");
    return;
  }
  await goToSentence(target.chapterFile, target.blockId, target.sentenceId);
}

onMounted(() => void open());
onBeforeRouteLeave(confirmLeave);
useCloseGuard(confirmLeave);
onBeforeRouteUpdate(confirmLeave);
onBeforeUnmount(() => {
  canvas.value?.commitActive();
  void session.flushSave().finally(() => session.reset());
});
</script>

<template>
  <div class="translate-shell" :style="palette">
    <ProjectTopbar
      :title="session.manifest?.title ?? '翻译'"
      :chapters="session.chapters"
      :current-chapter-file="session.currentChapterFile"
      :dirty="session.dirty"
      :saving="session.saving"
      :can-undo="session.canUndo"
      :can-redo="session.canRedo"
      :show-side="side === 'panel'"
      :show-preview="side === 'preview'"
      @back="router.push({ name: 'library' })"
      @select-chapter="selectChapter"
      @toggle-side="side = side === 'panel' ? 'none' : 'panel'"
      @toggle-preview="side = side === 'preview' ? 'none' : 'preview'"
      @menu="onMenu"
      @ai="openAi"
    />

    <div
      class="translate-body"
      :class="`translate-body--${side}`"
      :style="{ '--editor-font-size': `${editorPrefs.fontSize}px` }"
    >
      <main class="ts-main">
        <NSpin class="ts-spin" :show="session.chapterLoading">
          <TranslationCanvas
            v-if="session.chapter"
            :key="`${session.projectId}:${session.currentChapterFile}`"
            ref="canvas"
            :chapter="session.chapter"
            :initial-selection="savedSelection"
            :source-lang="session.manifest?.source_lang"
            :target-lang="session.manifest?.target_lang"
            @save-translation="(b, s, t) => session.injectTranslation(b, s, t)"
            @select-sentence="onSelect"
            @source-menu="openMenu"
            @edit-note="editNote"
          />
          <NEmpty
            v-else-if="!session.chapterLoading"
            description="这本书还没有章节"
            class="ts-empty"
          />
        </NSpin>
      </main>

      <PreviewPane
        v-if="side === 'preview' && session.chapter"
        :blocks="session.chapter.blocks"
        :asset-url="assetUrl"
        :focused="selection"
        @select="(b, s) => canvas?.selectSentence(b, s)"
        @close="side = 'none'"
      />

      <aside v-if="side === 'panel'" class="ts-side">
        <NTabs
          v-model:value="panelTab"
          type="line"
          size="small"
          class="ts-tabs"
          pane-class="ts-pane"
        >
          <NTabPane name="glossary" tab="术语">
            <GlossaryManager v-if="book" :library-id="book.bookId" />
          </NTabPane>
          <NTabPane name="ai" tab="AI">
            <AiChat
              :messages="conversation.messages.value"
              :availability="conversation.availability.value"
              :busy="conversation.busy.value"
              :can-ask="conversation.canAsk.value"
              :focus="focusRef"
              focus-action-label="翻译建议"
              empty-hint="选中左侧一句，点「翻译建议」让 AI 推敲译文；术语表会一并参考。"
              @ask="conversation.askQuestion"
              @ask-focus="
                canvas?.commitActive();
                conversation.askFocus();
              "
              @clear-focus="selection = null"
              @stop="conversation.stop"
              @retry="conversation.retry"
              @clear="conversation.clear"
              @close="side = 'none'"
              @open-settings="router.push({ name: 'settings', query: { section: 'ai' } })"
            />
          </NTabPane>
        </NTabs>
      </aside>
    </div>

    <footer class="ts-status">
      <span>本章 {{ sentenceTotal }} 句 · 已译 {{ translatedTotal }}</span>
      <span class="ts-keys">Enter 下一句 · ↑↓ 切换 · Shift+Enter 换行 · 原文右键调整结构</span>
    </footer>

    <NDropdown
      trigger="manual"
      placement="bottom-start"
      size="small"
      :show="menu !== null"
      :x="menu?.x ?? 0"
      :y="menu?.y ?? 0"
      :options="menu?.options ?? []"
      @select="onMenuSelect"
      @clickoutside="menu = null"
    />
    <SourceTextDialog
      :text="textDialog?.text ?? null"
      @save="saveText"
      @close="textDialog = null"
    />
    <BlockFormatDialog :block="formatBlock" @save="saveFormat" @close="formatBlockId = null" />
    <DraftDialog
      :show="aiDialog === 'draft'"
      :chapter="session.chapter"
      :current-sentence-id="selection?.sentenceId ?? null"
      :brief="session.editor.translationBrief ?? ''"
      :run="draft.state"
      @update:brief="session.setBrief"
      @start="draft.start"
      @stop="draft.stop"
      @close="aiDialog = null"
    />
    <StructureDialog
      :show="aiDialog === 'structure'"
      :chapter="session.chapter"
      :source-lang="session.manifest?.source_lang ?? ''"
      :title="session.manifest?.title ?? null"
      @apply="applyStructure"
      @close="aiDialog = null"
    />
    <AnnotationEditor
      v-if="annotationBlock"
      :block="annotationBlock"
      :draft="annotation?.draft ?? null"
      @save="saveAnnotation"
      @close="annotation = null"
    />
  </div>
</template>

<style scoped>
.translate-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  color: var(--r-text);
  background: var(--r-bg);
}
.translate-body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}
.translate-body--preview {
  grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
}
.translate-body--panel {
  grid-template-columns: minmax(0, 1fr) 360px;
}
.ts-main {
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}
/* The canvas is its own scroll container (it renders lazily against it). */
.ts-spin,
.ts-spin :deep(.n-spin-container),
.ts-spin :deep(.n-spin-content) {
  height: 100%;
}
.ts-empty {
  padding-top: 20vh;
}
.ts-side {
  min-width: 0;
  min-height: 0;
  display: flex;
  border-left: 1px solid var(--r-border);
  background: var(--r-panel-bg);
}
.ts-tabs {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.ts-tabs :deep(.n-tabs-nav) {
  padding: 0 12px;
}
.ts-tabs :deep(.n-tabs-pane-wrapper) {
  flex: 1;
  min-height: 0;
}
.ts-tabs :deep(.ts-pane) {
  height: 100%;
  padding: 0;
  overflow: auto;
}
.ts-tabs :deep(.glossary-manager) {
  padding: 12px 16px;
}
.ts-status {
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 0 16px;
  border-top: 1px solid var(--r-border);
  color: var(--r-text-faint);
  background: var(--r-bar-bg);
  font-size: 12px;
}
@media (max-width: 900px) {
  .ts-keys {
    display: none;
  }
}
:global(.export-issues) {
  max-height: 50vh;
  overflow: auto;
  margin: 0;
  padding-left: 18px;
}
:global(.export-issues li) {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}
:global(.export-issues button) {
  flex-shrink: 0;
  border: 0;
  padding: 0;
  color: var(--accent);
  background: none;
  cursor: pointer;
}
</style>
