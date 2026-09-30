<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Bot } from "@lucide/vue";
import { NEmpty, NSpin, NDrawer, NDrawerContent, useMessage } from "naive-ui";
import DictionaryPanel from "../components/DictionaryPanel.vue";
import LanguageCapabilities from "../../../components/LanguageCapabilities.vue";
import { getBook, setBookWordMode, type BookRecord, type WordMode } from "../../../api/books";
import ReaderTopbar from "../components/ReaderTopbar.vue";
import ChapterContent from "../components/ChapterContent.vue";
import AiPanel from "../components/AiPanel.vue";
import WordLookupPopover from "../components/WordLookupPopover.vue";
import AiChat from "../../assistant/components/AiChat.vue";
import { useChapter } from "../composables/useChapter";
import { useAssistantConversation } from "../../assistant/composables/useAssistantConversation";
import { toSentenceRef } from "../../assistant/model/chatRequest";
import { useDictionaryLookup } from "../composables/useDictionaryLookup";
import { useRuntimeTokenization } from "../composables/useRuntimeTokenization";
import { useReadingProgress } from "../composables/useReadingProgress";
import { useReadingTypographyStore } from "../../../stores/readingTypography";
import { useReaderPanelsStore } from "../stores/readerPanels";
import { useReadingPalette } from "../../../theme/useReadingPalette";
import type { ChatContext } from "../../../api/ai";
import type { TokenAnchor, ViewMode } from "../types";
import type { Sentence, Token } from "../../../types/srpkg";
import type { HistorySource } from "../../../api/history";
import { historyLocation } from "../../history/historyLocation";
import { useBookReadings } from "../composables/useBookReadings";
import { applyReadingOverrides } from "../model/readingOverrides";
import ReadingCorrectionDialog from "../components/ReadingCorrectionDialog.vue";
import BookGlossaryDrawer from "../components/BookGlossaryDrawer.vue";
import type { BookTermInput } from "../../../api/readings";

const props = defineProps<{ libraryId: string }>();
const message = useMessage();
const router = useRouter();
const route = useRoute();
const viewMode = ref<ViewMode>("bilingual");
const typography = useReadingTypographyStore();
const panels = useReaderPanelsStore();
const readerVars = useReadingPalette();
const paneRef = ref<HTMLElement | null>(null);
const initializing = ref(true);
const lookupAnchor = ref<TokenAnchor | null>(null);
/** AI 面板的当前句：点正文句子只设为当前句，由面板按钮决定是否发请求。 */
const focusedSentence = ref<Sentence | null>(null);
const showGlossary = ref(false);
const showDictionary = ref(false);
const book = ref<BookRecord | null>(null);
const wordMode = ref<WordMode>("sentence");
const modeSaving = ref(false);
const bookReadings = useBookReadings(toRef(props, "libraryId"), (msg) => message.error(msg));
const correctionTarget = ref<{
  token: Token;
  sentence: Sentence;
  chapterId: string;
  chapterFile: string;
} | null>(null);

const {
  manifest,
  chapter,
  loading,
  chapterLoading,
  titleText,
  blocks: originalBlocks,
  currentChapterFile,
  selectedChapterMeta,
  initialize,
} = useChapter(toRef(props, "libraryId"), {
  onError: (msg) => message.error(msg),
  onChapterLoaded: () => {
    // 对话跨章节保留；当前句属于旧章节，清掉。
    focusedSentence.value = null;
    lookupAnchor.value = null;
    correctionTarget.value = null;
    if (!initializing.value) {
      void nextTick().then(() => {
        if (paneRef.value) paneRef.value.scrollTop = 0;
        progress.attach();
        void progress.saveNow();
      });
    }
  },
});

const blocks = computed(() =>
  wordMode.value === "sentence"
    ? originalBlocks.value.map((block) => ({
        ...block,
        sentences: block.sentences.map((sentence) => ({ ...sentence, tokens: [] })),
      }))
    : applyReadingOverrides(
        originalBlocks.value,
        chapter.value?.chapter_id ?? "",
        bookReadings.data.value,
      ),
);
watch(blocks, (updated) => {
  if (focusedSentence.value)
    focusedSentence.value =
      updated
        .flatMap((block) => block.sentences)
        .find((sentence) => sentence.id === focusedSentence.value?.id) ?? null;
});

const chatContext = computed<ChatContext | null>(() => {
  const current = manifest.value;
  if (!current) return null;
  return {
    mode: "reading",
    title: current.title,
    sourceLang: current.source_lang,
    targetLang: current.target_lang,
    chapterTitle: selectedChapterMeta.value?.title ?? null,
    glossary: bookReadings.data.value.terms.map((entry) => ({
      term: entry.term,
      reading: entry.reading,
      gloss: entry.gloss || (entry.reading ? `本书固定读音：${entry.reading}` : (entry.note ?? "")),
      note: entry.note,
    })),
  };
});
const focusRef = computed(() =>
  focusedSentence.value ? toSentenceRef(blocks.value, focusedSentence.value) : null,
);
const conversation = useAssistantConversation({
  context: () => chatContext.value,
  focus: () => focusRef.value,
  archive: { source: querySource, onError: (msg) => message.warning(msg) },
});

function querySource(sentenceId = focusedSentence.value?.id): HistorySource {
  const block = blocks.value.find((item) =>
    item.sentences.some((sentence) => sentence.id === sentenceId),
  );
  return {
    libraryId: props.libraryId,
    projectId: null,
    sourceTitle: manifest.value?.title ?? null,
    chapterId: selectedChapterMeta.value?.id ?? null,
    chapterTitle: selectedChapterMeta.value?.title ?? null,
    chapterFile: currentChapterFile.value || null,
    blockId: block?.id ?? null,
    sentenceId: sentenceId ?? null,
  };
}

const runtimeTokenization = useRuntimeTokenization(manifest, chapter, wordMode);
const dictionaryLookup = useDictionaryLookup({
  source: querySource,
  onError: (msg) => message.warning(msg),
});
const chapters = computed(() => manifest.value?.chapters ?? []);
const sidePanelOpen = computed(() => panels.prefs.aiOpen);
const readerLayout = computed(() => ({ "--reader-panel-width": `${panels.prefs.aiWidth}px` }));

const progress = useReadingProgress(toRef(props, "libraryId"), {
  getScrollEl: () => paneRef.value,
  getChapterId: () => selectedChapterMeta.value?.id,
  onError: (msg) => message.error(msg),
});

const progressPercent = computed(() => Math.round(progress.progress.value * 100));
const chapterIndex = computed(() =>
  chapters.value.findIndex((item) => item.file === currentChapterFile.value),
);
const bookTitle = computed(() => manifest.value?.title ?? "正在打开书籍");

async function goBackToLibrary() {
  await router.push({ name: "library" });
}

function toggleAiPanel() {
  panels.prefs.aiOpen = !panels.prefs.aiOpen;
}

async function toggleWordMode() {
  if (modeSaving.value) return;
  modeSaving.value = true;
  const mode = wordMode.value === "auto" ? "sentence" : "auto";
  try {
    await setBookWordMode(props.libraryId, mode);
    wordMode.value = mode;
    closeLookup();
  } catch (cause) {
    message.error(String(cause));
  } finally {
    modeSaving.value = false;
  }
}
async function openEditing() {
  if (!book.value?.projectId) return;
  await progress.saveNow();
  await router.push({
    name: "translate",
    params: { projectId: book.value.projectId },
    query: {
      chapterFile: currentChapterFile.value,
      chapterId: chapter.value?.chapter_id,
      sentenceId: focusedSentence.value?.id,
    },
  });
}
function askManualWord(query: string) {
  showDictionary.value = false;
  panels.prefs.aiOpen = true;
  conversation.askQuestion(query);
}

function lookupToken(token: Token, sentence: Sentence, anchor: TokenAnchor) {
  const currentManifest = manifest.value;
  if (!currentManifest) return;
  lookupAnchor.value = anchor;
  void dictionaryLookup.lookupToken(
    currentManifest.source_lang,
    currentManifest.target_lang,
    token,
    sentence,
  );
}

function closeLookup() {
  lookupAnchor.value = null;
}

const lookupBookTerm = computed(
  () =>
    bookReadings.data.value.terms.find(
      (term) => term.term === dictionaryLookup.state.token?.surface,
    ) ?? null,
);
const targetBookTerm = computed(
  () =>
    bookReadings.data.value.terms.find(
      (term) => term.term === correctionTarget.value?.token.surface,
    ) ?? null,
);
const targetCorrection = computed(() => {
  const target = correctionTarget.value;
  return target
    ? (bookReadings.data.value.corrections.find(
        (entry) =>
          entry.chapterId === target.chapterId &&
          entry.sentenceId === target.sentence.id &&
          entry.s === target.token.s &&
          entry.e === target.token.e,
      ) ?? null)
    : null;
});

function openReadingCorrection() {
  const { token, sentence } = dictionaryLookup.state;
  if (!token || !sentence || !chapter.value || !bookReadings.ready.value) return;
  bookReadings.error.value = null;
  correctionTarget.value = {
    token: { ...token },
    sentence,
    chapterId: chapter.value.chapter_id,
    chapterFile: currentChapterFile.value,
  };
  closeLookup();
}

async function saveReading(value: {
  scope: "occurrence" | "book";
  reading: string;
  gloss: string;
  note: string;
}) {
  const target = correctionTarget.value;
  if (!target) return;
  const saved =
    value.scope === "book"
      ? await bookReadings.saveTerm({
          id: targetBookTerm.value?.id ?? null,
          term: target.token.surface,
          reading: value.reading,
          gloss: value.gloss,
          note: value.note || null,
        })
      : await bookReadings.saveCorrection({
          chapterId: target.chapterId,
          chapterFile: target.chapterFile,
          sentenceId: target.sentence.id,
          s: target.token.s,
          e: target.token.e,
          surface: target.token.surface,
          reading: value.reading,
        });
  if (saved && correctionTarget.value === target) {
    correctionTarget.value = null;
    message.success("读音已保存");
  }
}

async function restoreReading() {
  if (!targetCorrection.value) return;
  const target = correctionTarget.value;
  if (await bookReadings.deleteCorrection(targetCorrection.value.id)) {
    if (correctionTarget.value === target) correctionTarget.value = null;
    message.success("已移除当前修正");
  }
}

async function saveTerm(input: BookTermInput) {
  if (await bookReadings.saveTerm(input)) message.success("本书词条已保存");
}

function openLanguageResources() {
  closeLookup();
  void router.push({ name: "settings", query: { section: "resources" } });
}

function openAiSettings() {
  void router.push({ name: "settings", query: { section: "ai" } });
}

// 再点一次同一句取消选中。
function toggleFocus(sentence: Sentence) {
  focusedSentence.value = focusedSentence.value?.id === sentence.id ? null : sentence;
}

// 查词弹窗的「问 AI」：打开面板，把词所在句设为当前句，并立即提问。
function askAiAboutToken() {
  const { token, sentence } = dictionaryLookup.state;
  if (!token || !sentence) return;
  closeLookup();
  panels.prefs.aiOpen = true;
  focusedSentence.value = sentence;
  conversation.askWord(token, sentence, blocks.value);
}

// 路由复用同一组件切换到另一本书时，旧书的对话不再适用。
watch(
  () => props.libraryId,
  () => {
    conversation.clear();
    focusedSentence.value = null;
    correctionTarget.value = null;
    showGlossary.value = false;
  },
);

function goChapter(delta: number) {
  const next = chapters.value[chapterIndex.value + delta];
  if (next) currentChapterFile.value = next.file;
}

function onReaderScroll() {
  if (lookupAnchor.value) closeLookup();
}

function onKeydown(event: KeyboardEvent) {
  if (showGlossary.value || showDictionary.value || correctionTarget.value) return;
  const el = paneRef.value;
  const target = event.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)
  )
    return;
  switch (event.key) {
    case " ":
      if (!el) return;
      event.preventDefault();
      el.scrollBy({ top: (event.shiftKey ? -1 : 1) * el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "PageDown":
      if (!el) return;
      event.preventDefault();
      el.scrollBy({ top: el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "PageUp":
      if (!el) return;
      event.preventDefault();
      el.scrollBy({ top: -el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "Home":
      event.preventDefault();
      progress.jumpTo("top");
      break;
    case "End":
      event.preventDefault();
      progress.jumpTo("bottom");
      break;
    case "ArrowLeft":
      event.preventDefault();
      goChapter(-1);
      break;
    case "ArrowRight":
      event.preventDefault();
      goChapter(1);
      break;
  }
}

onMounted(async () => {
  try {
    book.value = await getBook(props.libraryId);
    wordMode.value = book.value.wordMode;
  } catch (cause) {
    message.error(`打开书籍失败：${String(cause)}`);
  }
  const saved = await progress.loadSaved();
  const target = historyLocation(route.query);
  await initialize(target.chapterId ?? saved?.chapterId);
  await nextTick();
  progress.attach();
  if (target.chapterId) {
    if (selectedChapterMeta.value?.id === target.chapterId) {
      const sentence = blocks.value
        .flatMap((block) => block.sentences)
        .find((item) => item.id === target.sentenceId);
      focusedSentence.value = sentence ?? null;
      const anchor = target.sentenceId
        ? paneRef.value?.querySelector(`[data-sentence-id="${CSS.escape(target.sentenceId)}"]`)
        : target.blockId
          ? paneRef.value?.querySelector(`[data-block-id="${CSS.escape(target.blockId)}"]`)
          : null;
      if (anchor) anchor.scrollIntoView({ block: "center" });
      else if (target.blockId) progress.scrollToAnchor(target.blockId, 0);
    } else message.warning("原章节已不存在，已打开书籍首页。");
  } else if (saved) progress.scrollToAnchor(saved.blockId, saved.scrollRatio);
  initializing.value = false;
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("resize", closeLookup);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("resize", closeLookup);
});
</script>

<template>
  <main class="reader-shell" :style="readerVars">
    <ReaderTopbar
      v-model:view-mode="viewMode"
      v-model:current-chapter-file="currentChapterFile"
      :book-title="bookTitle"
      :chapters="chapters"
      :progress-percent="progressPercent"
      :ai-open="panels.prefs.aiOpen"
      :sentence-mode="wordMode === 'sentence'"
      :mode-saving="modeSaving"
      :can-edit="Boolean(book?.projectId)"
      @back="goBackToLibrary"
      @toggle-ai="toggleAiPanel"
      @open-glossary="showGlossary = true"
      @open-dictionary="showDictionary = true"
      @toggle-word-mode="toggleWordMode"
      @edit="openEditing"
      @jump-top="progress.jumpTo('top')"
      @jump-bottom="progress.jumpTo('bottom')"
    />

    <NSpin :show="loading || chapterLoading" class="reader-spin">
      <section v-if="!loading && !chapter" class="reader-empty">
        <NEmpty description="没有可阅读的章节" />
      </section>

      <section
        v-else
        class="reader-grid"
        :class="{ 'reader-grid--solo': !sidePanelOpen }"
        :style="readerLayout"
        :aria-label="titleText"
      >
        <article ref="paneRef" class="reader-pane" @scroll.passive="onReaderScroll">
          <div
            v-if="runtimeTokenization.status.value === 'missing_dictionary'"
            class="resource-notice"
          >
            <span>分词资源尚未安装，仍可逐句阅读或手动查词。</span>
            <button type="button" @click="openLanguageResources">打开语言资源</button>
          </div>

          <div
            v-else-if="runtimeTokenization.status.value === 'error'"
            class="resource-notice resource-notice--error"
          >
            <span>章节分词失败：{{ runtimeTokenization.error.value }}</span>
          </div>
          <div
            v-else-if="runtimeTokenization.status.value === 'running'"
            class="tokenizing-status"
            role="status"
          >
            正在准备点词查询
          </div>

          <details v-if="manifest" class="resource-notice">
            <summary>{{ wordMode === "sentence" ? "句级阅读" : "词语辅助" }} · 语言资源</summary>
            <LanguageCapabilities :language="manifest.source_lang" />
          </details>
          <div class="reader-pane__inner" :style="typography.cssVars">
            <ChapterContent
              :blocks="blocks"
              :view-mode="viewMode"
              :library-id="libraryId"
              :current-block-id="progress.currentBlockId.value"
              :highlight="typography.prefs.highlightCurrentLine"
              :focused-sentence-id="focusedSentence?.id ?? null"
              @ask-token="lookupToken"
              @select-sentence="toggleFocus"
            />
          </div>
        </article>

        <AiPanel
          v-if="sidePanelOpen"
          :width="panels.prefs.aiWidth"
          @update:width="panels.setAiWidth"
        >
          <AiChat
            :messages="conversation.messages.value"
            :availability="conversation.availability.value"
            :busy="conversation.busy.value"
            :can-ask="conversation.canAsk.value"
            :focus="focusRef"
            @ask="conversation.askQuestion"
            @ask-focus="conversation.askFocus"
            @clear-focus="focusedSentence = null"
            @stop="conversation.stop"
            @retry="conversation.retry"
            @clear="conversation.clear"
            @close="panels.prefs.aiOpen = false"
            @open-settings="openAiSettings"
          />
        </AiPanel>

        <button
          v-else
          class="panel-launcher"
          type="button"
          aria-label="打开 AI 句子分析"
          @click="panels.prefs.aiOpen = true"
        >
          <Bot :size="17" /><span>AI 分析</span>
        </button>
      </section>
    </NSpin>

    <WordLookupPopover
      v-if="lookupAnchor"
      :anchor="lookupAnchor"
      :state="dictionaryLookup.state"
      :book-term="lookupBookTerm"
      :can-correct="bookReadings.ready.value && /^ja(?:[-_]|$)/i.test(manifest?.source_lang ?? '')"
      @close="closeLookup"
      @settings="openLanguageResources"
      @ask-ai="askAiAboutToken"
      @correct-reading="openReadingCorrection"
    />
    <ReadingCorrectionDialog
      v-if="correctionTarget"
      :token="correctionTarget.token"
      :sentence-text="correctionTarget.sentence.text"
      :book-term="targetBookTerm"
      :has-correction="Boolean(targetCorrection)"
      :saving="bookReadings.saving.value"
      :error="bookReadings.error.value"
      @close="correctionTarget = null"
      @save="saveReading"
      @restore="restoreReading"
    />
    <BookGlossaryDrawer
      :show="showGlossary"
      :title="bookTitle"
      :language="manifest?.source_lang ?? 'ja'"
      :entries="bookReadings.data.value.terms"
      :loading="bookReadings.loading.value"
      :saving="bookReadings.saving.value"
      :ready="bookReadings.ready.value"
      :error="bookReadings.error.value"
      @close="showGlossary = false"
      @reload="bookReadings.reload"
      @save="saveTerm"
      @remove="bookReadings.deleteTerm"
    />
    <NDrawer
      :show="showDictionary"
      :width="460"
      :style="{ maxWidth: '100vw' }"
      @update:show="showDictionary = $event"
      ><NDrawerContent title="词典" closable
        ><DictionaryPanel
          v-if="showDictionary"
          :language="manifest?.source_lang"
          :book-id="libraryId"
          :book-title="bookTitle"
          can-ask-ai
          @ask-ai="askManualWord" /></NDrawerContent
    ></NDrawer>
  </main>
</template>

<style scoped>
.reader-shell {
  height: 100%;
  color: var(--r-text-strong);
  background: var(--r-bg);
  overflow: hidden;
}
.reader-spin {
  height: calc(100% - 64px);
}
.reader-spin :deep(.n-spin-content),
.reader-spin :deep(.n-spin-container) {
  height: 100%;
}
.reader-empty {
  height: 100%;
  display: grid;
  place-items: center;
}
.reader-grid {
  position: relative;
  height: 100%;
  display: grid;
  grid-template-columns: minmax(0, 1fr) var(--reader-panel-width, 360px);
}
.reader-grid--solo {
  grid-template-columns: minmax(0, 1fr);
}
.reader-pane {
  min-width: 0;
  overflow: auto;
  background: var(--r-bg);
}
.reader-pane__inner {
  width: min(820px, 100%);
  margin: 0 auto;
  padding: 42px var(--reader-page-padding, 34px) 96px;
}
.panel-launcher {
  position: absolute;
  top: 14px;
  right: 14px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: 1px solid var(--r-border);
  border-radius: 8px;
  padding: 8px 10px;
  color: var(--r-text);
  background: var(--r-panel-bg);
  box-shadow: 0 8px 24px rgba(50, 35, 24, 0.12);
  cursor: pointer;
}
.panel-launcher:hover {
  border-color: var(--r-accent);
  color: var(--r-accent);
}
.resource-notice {
  position: sticky;
  z-index: 4;
  top: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-bottom: 1px solid var(--r-border);
  padding: 9px 16px;
  color: var(--r-text-dim);
  background: color-mix(in srgb, var(--r-bar-bg) 94%, transparent);
  font-size: 12px;
}
.resource-notice button {
  border: 0;
  padding: 0;
  color: var(--r-accent);
  background: transparent;
  cursor: pointer;
}
.resource-notice--error {
  color: var(--danger);
}
details.resource-notice {
  position: static;
  display: block;
}
details.resource-notice summary {
  cursor: pointer;
}
.tokenizing-status {
  position: sticky;
  z-index: 3;
  top: 10px;
  width: max-content;
  margin: 0 auto;
  border-radius: 8px;
  padding: 7px 10px;
  color: var(--r-text-faint);
  background: var(--r-panel-bg);
  font-size: 11px;
  box-shadow: var(--shadow-sm);
}
@media (max-width: 960px) {
  .reader-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .reader-grid :deep(.ai-panel) {
    position: absolute;
    z-index: 5;
    inset: 0 0 0 auto;
    width: min(var(--reader-panel-width), 48vw);
    box-shadow: var(--shadow-md);
  }
}
</style>
