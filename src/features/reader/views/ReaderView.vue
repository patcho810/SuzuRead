<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from "vue";
import { onBeforeRouteLeave, useRoute, useRouter } from "vue-router";
import { NEmpty, NSpin, NDrawer, NDrawerContent, useDialog, useMessage } from "naive-ui";
import DictionaryPanel from "../components/DictionaryPanel.vue";
import { getBook, setBookWordMode, type BookRecord, type WordMode } from "../../../api/books";
import ReaderTopbar from "../components/ReaderTopbar.vue";
import BookFlow from "../components/BookFlow.vue";
import type { FlowTarget } from "../model/flowSections";
import {
  editableSentenceOf,
  focusOnClick,
  focusedSentenceOf,
  initialFocus,
  stepFocusBlock,
  stepFocusSentence,
  type ReaderFocus,
} from "../model/focusNavigation";
import { srpkgAssetUrl } from "../../../api/asset";
import AiPanel from "../components/AiPanel.vue";
import FocusNoteBody from "../components/FocusNoteBody.vue";
import { useTranslationEditing } from "../composables/useTranslationEditing";
import { useCloseGuard } from "../../../composables/closeGuards";
import WordLookupPopover from "../components/WordLookupPopover.vue";
import AiChat from "../../assistant/components/AiChat.vue";
import { useChapter } from "../composables/useChapter";
import { useAssistantConversation } from "../../assistant/composables/useAssistantConversation";
import { toSentenceRef } from "../../assistant/model/chatRequest";
import { useDictionaryLookup } from "../composables/useDictionaryLookup";
import { useRuntimeTokenization } from "../composables/useRuntimeTokenization";
import { withoutTokens } from "../model/withoutTokens";
import { useReadingProgress } from "../composables/useReadingProgress";
import { useReadingTypographyStore } from "../../../stores/readingTypography";
import { useReaderPanelsStore } from "../stores/readerPanels";
import { useReadingPalette } from "../../../theme/useReadingPalette";
import type { ChatContext } from "../../../api/ai";
import type { TokenAnchor } from "../types";
import type { Sentence, Token } from "../../../types/srpkg";
import type { TextLocation, TextRange } from "../../../types/layout";
import BookSearch from "../../book-search/BookSearch.vue";
import type { BookSearchMatch } from "../../book-search/model";
import { loadChapter } from "../../../api/package";
import type { HistorySource } from "../../../api/history";
import { historyLocation } from "../../history/historyLocation";
import { selectedPassage } from "../model/selectedPassage";
import GlossaryManager from "../../glossaries/GlossaryManager.vue";
import { useGlossaries } from "../../glossaries/useGlossaries";

// 路由按 fullPath 重新挂载，本组件一次挂载只对应一本书。
const props = defineProps<{ libraryId: string }>();
const message = useMessage();
const dialog = useDialog();
const router = useRouter();
const route = useRoute();
/** 是否显示焦点高亮（隐藏时焦点状态仍持续维护用于滑屏，但不显示高亮，译文改由鼠标点击查看）。 */
const showFocus = ref(true);
const typography = useReadingTypographyStore();
const panels = useReaderPanelsStore();
const readerVars = useReadingPalette();
const flowRef = ref<InstanceType<typeof BookFlow> | null>(null);
const chapterTarget = ref<FlowTarget>("start");
let nextChapterTarget: FlowTarget = "start";
const typographyKey = computed(() => JSON.stringify(typography.cssVars));
const assetUrl = (path: string) => srpkgAssetUrl(props.libraryId, path);
const initializing = ref(true);
const lookupAnchor = ref<TokenAnchor | null>(null);
/** 贯穿「聚焦 / 原文」两种模式的统一焦点（原文模式下隐形跟随，不显示高亮条）。 */
const readingFocus = ref<ReaderFocus | null>(null);
const translationOpen = ref(false);
/** AI 面板的当前句：点正文句子或聚焦切换时同步，由面板按钮决定是否发请求。 */
const focusedSentence = ref<Sentence | null>(null);
const drawer = ref<"glossary" | "dictionary" | "search" | null>(null);
const book = ref<BookRecord | null>(null);
const wordMode = ref<WordMode>("sentence");
const modeSaving = ref(false);
const glossaries = useGlossaries(toRef(props, "libraryId"));

const {
  manifest,
  chapter,
  loading,
  chapterLoading,
  blocks: chapterBlocks,
  currentChapterFile,
  selectedChapterMeta,
  initialize,
  load: loadChapterFile,
} = useChapter(props.libraryId, {
  onError: (msg) => message.error(msg),
  onChapterLoaded: () => {
    // 对话跨章节保留；当前句与译文展开属于旧章节，清掉。
    focusedSentence.value = null;
    lookupAnchor.value = null;
    translationOpen.value = false;
    if (!initializing.value) {
      chapterTarget.value = nextChapterTarget;
      nextChapterTarget = "start";
      const next = initialFocus(chapterBlocks.value, chapterTarget.value);
      readingFocus.value = next;
      focusedSentence.value = focusedSentenceOf(chapterBlocks.value, next);
      void nextTick(() => next && flowRef.value?.centerFocus(next, true));
    }
  },
});

const runtimeTokenization = useRuntimeTokenization(manifest, chapter, wordMode);
/**
 * Runtime tokenization fills tokens in place; reading its status here hands the
 * reader a new array once tokens are ready so the text is re-rendered clickable.
 */
const blocks = computed(() => {
  if (wordMode.value === "sentence") return chapterBlocks.value.map(withoutTokens);
  void runtimeTokenization.status.value;
  return [...chapterBlocks.value];
});
const allSentences = computed(() => blocks.value.flatMap((block) => block.sentences));

// ---- 译文编辑：页边 / 底部译文框就地编辑，草稿绑定在自己的那一句上 ----
const editableTarget = computed(() =>
  book.value?.projectId ? editableSentenceOf(blocks.value, readingFocus.value) : null,
);
const editing = useTranslationEditing({
  bookId: () => props.libraryId,
  applyLocal: (target, text) => {
    if (target.chapterFile !== currentChapterFile.value) return;
    const sentence = chapter.value?.blocks
      .find((block) => block.id === target.blockId)
      ?.sentences.find((item) => item.id === target.sentenceId);
    if (sentence) sentence.translation = text.trim() ? { text, translator: "human" } : null;
  },
  onError: (msg) => message.error(msg),
});
/** The draft is shown only on the sentence it belongs to. */
const noteDraft = computed(() => {
  const draft = editing.draft.value;
  const target = editableTarget.value;
  if (!draft || !target || draft.chapterFile !== currentChapterFile.value) return null;
  return draft.sentenceId === target.sentence.id ? { key: draft.key, text: draft.text } : null;
});
const noteHint = computed(() => {
  const block = blocks.value.find((item) => item.id === readingFocus.value?.blockId);
  if (!book.value?.projectId || !block || block.type === "image" || editableTarget.value)
    return null;
  return showFocus.value ? "点选其中一句即可编辑译文" : "显示焦点后可逐句编辑译文";
});

function startEditing() {
  const target = editableTarget.value;
  if (!target) return;
  editing.start(
    {
      chapterFile: currentChapterFile.value,
      blockId: target.blockId,
      sentenceId: target.sentence.id,
    },
    target.sentence.translation?.text ?? "",
  );
}

/** Enter commits and moves on to the next sentence; blur only commits. */
function commitNote(key: number, next: boolean) {
  const draft = editing.draft.value;
  if (!draft || draft.key !== key) return;
  editing.commit(key);
  if (!next || draft.chapterFile !== currentChapterFile.value) return;
  const from = { blockId: draft.blockId, sentenceId: draft.sentenceId };
  const following = stepFocusSentence(blocks.value, from, 1);
  if (!following || following.sentenceId === draft.sentenceId) return;
  applyFocus(following, { keepTranslation: true });
  translationOpen.value = true;
  startEditing();
}

// Whatever moves the note away from the draft's sentence (focus, scroll, chapter, closing the
// note) first commits the draft to its own sentence.
watch([() => editableTarget.value?.sentence.id, currentChapterFile, translationOpen], () => {
  const draft = editing.draft.value;
  if (!draft) return;
  if (
    !translationOpen.value ||
    draft.chapterFile !== currentChapterFile.value ||
    draft.sentenceId !== editableTarget.value?.sentence.id
  )
    editing.commit();
});

/**
 * Before this chapter or page goes away: save every edit, or let the reader choose between
 * staying to retry and going on without the failed edits. Editing stays paused when the reader
 * goes on — the router may still be loading the next page — and resumes only when they stay;
 * whoever goes on releases it once the move is done or has failed.
 */
async function handOff(goLabel: string): Promise<boolean> {
  if (await editing.settle()) return true;
  const go = await new Promise<boolean>((resolve) => {
    dialog.warning({
      title: "译文未能保存",
      content: `有译文修改还没有保存成功。留在这里，下次${goLabel}时会再试一次；继续会丢失这些修改。`,
      positiveText: "留在这里",
      negativeText: `放弃修改并${goLabel}`,
      onPositiveClick: () => resolve(false),
      onNegativeClick: () => resolve(true),
      onClose: () => resolve(false),
      onMaskClick: () => resolve(false),
      onEsc: () => resolve(false),
    });
  });
  if (go) editing.discardFailed();
  else editing.release();
  return go;
}

onBeforeRouteLeave(() => handOff("离开"));
// A navigation that still fails after the guard let it through must not leave editing paused.
const stopAfterEach = router.afterEach((_to, _from, failure) => {
  if (failure) editing.release();
});
onBeforeUnmount(stopAfterEach);
useCloseGuard(() => handOff("关闭"));

const chatContext = computed<ChatContext | null>(() => {
  const current = manifest.value;
  if (!current) return null;
  return {
    mode: "reading",
    title: current.title,
    sourceLang: current.source_lang,
    targetLang: current.target_lang,
    chapterTitle: selectedChapterMeta.value?.title ?? null,
    glossary: glossaries.resolved.value.entries.map((entry) => ({
      term: entry.term,
      reading: entry.reading ?? null,
      gloss: entry.gloss || entry.note || "",
      note: entry.note ?? null,
    })),
  };
});
const focusRef = computed(() =>
  focusedSentence.value ? toSentenceRef(blocks.value, focusedSentence.value) : null,
);
const conversation = useAssistantConversation({
  context: () => chatContext.value,
  focus: () => focusRef.value,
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

const dictionaryLookup = useDictionaryLookup({
  source: querySource,
  onError: (msg) => message.warning(msg),
});
const chapters = computed(() => manifest.value?.chapters ?? []);
const readerLayout = computed(() => ({ "--reader-panel-width": `${panels.prefs.aiWidth}px` }));
const progress = useReadingProgress(toRef(props, "libraryId"), {
  getChapterId: () => chapter.value?.chapter_id,
  onError: (msg) => message.error(msg),
});
const progressPercent = computed(() => Math.round(progress.progress.value * 100));
const chapterIndex = computed(() =>
  chapters.value.findIndex((item) => item.file === currentChapterFile.value),
);
const bookTitle = computed(() => manifest.value?.title ?? "正在打开书籍");

async function toggleWordMode() {
  if (modeSaving.value) return;
  modeSaving.value = true;
  const mode = wordMode.value === "auto" ? "sentence" : "auto";
  try {
    await setBookWordMode(props.libraryId, mode);
    wordMode.value = mode;
    lookupAnchor.value = null;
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
  drawer.value = null;
  panels.prefs.aiOpen = true;
  conversation.askQuestion(query);
}

function lookupToken(token: Token, sentence: Sentence, anchor: TokenAnchor) {
  const current = manifest.value;
  if (!current) return;
  lookupAnchor.value = anchor;
  void dictionaryLookup.lookupToken(current.source_lang, current.target_lang, token, sentence);
}

function lookupSelection(ranges: TextRange[], x: number, y: number) {
  const current = manifest.value;
  const passage = current && selectedPassage(blocks.value, ranges);
  if (!current || !passage) return;
  const surface = passage.text;
  if (!surface.trim() || [...surface].length > 200) {
    message.info("请选取不超过 200 字的词语进行查询。");
    return;
  }
  const anchor = { top: y, bottom: y, left: x, right: x, width: 0, height: 0 };
  if (passage.sentence) {
    const token = {
      s: passage.start,
      e: passage.end,
      surface,
      phonetic: null,
      lemma: null,
      pos: null,
    };
    lookupToken(token, passage.sentence, anchor);
    return;
  }
  lookupAnchor.value = anchor;
  void dictionaryLookup.lookupText(
    current.source_lang,
    current.target_lang,
    surface,
    passage.context,
    passage.sourceSentenceId,
  );
}

function openLanguageResources() {
  lookupAnchor.value = null;
  void router.push({ name: "settings", query: { section: "resources" } });
}

function openAiSettings() {
  void router.push({ name: "settings", query: { section: "ai" } });
}

function toggleShowFocus() {
  showFocus.value = !showFocus.value;
  translationOpen.value = false;
}

function applyFocus(
  next: ReaderFocus | null,
  options: { center?: boolean; instant?: boolean; keepTranslation?: boolean } = {},
) {
  const changed =
    next?.blockId !== readingFocus.value?.blockId ||
    next?.sentenceId !== readingFocus.value?.sentenceId;
  readingFocus.value = next;
  if (changed && !options.keepTranslation) translationOpen.value = false;
  focusedSentence.value = focusedSentenceOf(blocks.value, next);
  if (next && options.center !== false) {
    void nextTick(() => flowRef.value?.centerFocus(next, options.instant));
  }
}

function onFocusClick(blockId: string, sentenceId: string | null) {
  if (!showFocus.value) {
    // 隐藏焦点时禁用 Space 查译文，改为鼠标点击直接切换该段译文（不强制滚屏）。
    const sameBlock = readingFocus.value?.blockId === blockId;
    if (sameBlock && translationOpen.value) {
      translationOpen.value = false;
      return;
    }
    applyFocus({ blockId, sentenceId: null }, { center: false, keepTranslation: true });
    translationOpen.value = true;
    return;
  }
  const next = focusOnClick(blocks.value, readingFocus.value, blockId, sentenceId);
  applyFocus(next, { center: true });
}

function onScrollFocus(blockId: string) {
  if (readingFocus.value?.blockId === blockId) return;
  readingFocus.value = { blockId, sentenceId: null };
  translationOpen.value = false;
  focusedSentence.value = focusedSentenceOf(blocks.value, readingFocus.value);
}

// 查词弹窗的「问 AI」：打开面板，把词所在句设为当前句，并立即提问。
function askAiAboutToken() {
  const { token, sentence, context } = dictionaryLookup.state;
  if (!token) return;
  lookupAnchor.value = null;
  panels.prefs.aiOpen = true;
  focusedSentence.value = sentence;
  if (sentence) conversation.askWord(token, sentence, blocks.value);
  else
    conversation.askQuestion(
      `请解释选中的「${token.surface}」。\n原文上下文：\n${context ?? token.surface}`,
    );
}

let switchingChapter = false;
async function openChapter(file: string, target: FlowTarget = "start") {
  if (switchingChapter || chapterLoading.value || file === currentChapterFile.value) return;
  switchingChapter = true;
  try {
    // The chapter on screen goes away: its edits must be on disk before another is read.
    if (!(await handOff("切换章节"))) return;
    void progress.saveNow();
    nextChapterTarget = target;
    await loadChapterFile(file);
  } finally {
    editing.release();
    switchingChapter = false;
  }
}

function goChapter(delta: number) {
  const next = chapters.value[chapterIndex.value + delta];
  if (next) void openChapter(next.file, delta < 0 ? "end" : "start");
}

function navigateSearch(match: BookSearchMatch) {
  drawer.value = null;
  if (match.chapterFile === currentChapterFile.value) {
    applyFocus(initialFocus(blocks.value, match), { center: true, instant: true });
  } else void openChapter(match.chapterFile, match);
}

function onPosition(location: TextLocation, ratio: number) {
  lookupAnchor.value = null;
  if (!initializing.value && !chapterLoading.value) progress.update(location, ratio);
}

function onKeydown(event: KeyboardEvent) {
  if (drawer.value || chapterLoading.value) return;
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea, select, button, [contenteditable=true], [role=dialog]"))
    return;
  const flow = flowRef.value;

  const actions: Record<string, () => void> = {
    ArrowDown: () => applyFocus(stepFocusBlock(blocks.value, readingFocus.value, 1)),
    ArrowUp: () => applyFocus(stepFocusBlock(blocks.value, readingFocus.value, -1)),
    PageDown: () => flow?.turnPage(1),
    PageUp: () => flow?.turnPage(-1),
    Home: () => applyFocus(initialFocus(blocks.value, "start"), { instant: true }),
    End: () => applyFocus(initialFocus(blocks.value, "end"), { instant: true }),
    Escape: () => {
      if (translationOpen.value) translationOpen.value = false;
      else if (showFocus.value && readingFocus.value?.sentenceId) {
        applyFocus({ blockId: readingFocus.value.blockId, sentenceId: null }, { center: false });
      }
    },
    ...(showFocus.value
      ? {
          ArrowRight: () => applyFocus(stepFocusSentence(blocks.value, readingFocus.value, 1)),
          ArrowLeft: () => applyFocus(stepFocusSentence(blocks.value, readingFocus.value, -1)),
          " ": () => {
            if (!readingFocus.value) {
              const next = initialFocus(blocks.value, chapterTarget.value);
              applyFocus(next, { center: true });
            }
            if (readingFocus.value) translationOpen.value = !translationOpen.value;
          },
        }
      : {
          " ": () => flow?.turnPage(event.shiftKey ? -1 : 1),
        }),
  };
  const action = actions[event.key];
  if (!action) return;
  event.preventDefault();
  action();
}

async function openBook() {
  try {
    book.value = await getBook(props.libraryId);
    wordMode.value = book.value.wordMode;
  } catch (cause) {
    message.error(`打开书籍失败：${String(cause)}`);
  }
  const saved = await progress.loadSaved();
  const target = historyLocation(route.query);
  await initialize(target.chapterId ?? saved?.chapterId);
  if (target.chapterId && selectedChapterMeta.value?.id === target.chapterId) {
    focusedSentence.value =
      allSentences.value.find((sentence) => sentence.id === target.sentenceId) ?? null;
    chapterTarget.value = {
      blockId: target.blockId ?? null,
      sentenceId: target.sentenceId ?? null,
      offset: 0,
    };
  } else if (target.chapterId) {
    message.warning("原章节已不存在，已打开书籍首页。");
  } else if (saved && saved.chapterId === chapter.value?.chapter_id) {
    chapterTarget.value = {
      blockId: saved.blockId,
      sentenceId: saved.sentenceId,
      offset: saved.textOffset ?? 0,
    };
  }
  const startFocus = initialFocus(blocks.value, chapterTarget.value);
  readingFocus.value = startFocus;
  focusedSentence.value = focusedSentenceOf(blocks.value, startFocus);
  initializing.value = false;
  if (startFocus) {
    void nextTick(() => flowRef.value?.centerFocus(startFocus, true));
  }
}

void openBook();
const closeLookup = () => (lookupAnchor.value = null);
onMounted(() => {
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
      :show-focus="showFocus"
      :current-chapter-file="currentChapterFile"
      :book-title="bookTitle"
      :chapters="chapters"
      :progress-percent="progressPercent"
      :ai-open="panels.prefs.aiOpen"
      :sentence-mode="wordMode === 'sentence'"
      :mode-saving="modeSaving"
      :can-edit="Boolean(book?.projectId)"
      @toggle-focus="toggleShowFocus"
      @update:current-chapter-file="openChapter($event)"
      @back="router.push({ name: 'library' })"
      @toggle-ai="panels.prefs.aiOpen = !panels.prefs.aiOpen"
      @open-glossary="drawer = 'glossary'"
      @open-dictionary="drawer = 'dictionary'"
      @search="drawer = 'search'"
      @toggle-word-mode="toggleWordMode"
      @edit="openEditing"
    />

    <NSpin :show="initializing || loading || chapterLoading" class="reader-spin">
      <section v-if="!loading && !chapter" class="reader-empty">
        <NEmpty description="没有可阅读的章节" />
      </section>

      <section
        v-else-if="chapter && !initializing"
        class="reader-grid"
        :class="{ 'reader-grid--solo': !panels.prefs.aiOpen }"
        :style="readerLayout"
      >
        <AiPanel
          v-if="panels.prefs.aiOpen"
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
        <article class="reader-pane">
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
          <div class="reader-pane__inner" :style="typography.cssVars">
            <BookFlow
              :key="chapter.chapter_id"
              ref="flowRef"
              :blocks="blocks"
              :bilingual="false"
              :interlinear="false"
              :focus-mode="true"
              :show-focus="showFocus"
              :active-focus="readingFocus"
              :show-translation="translationOpen"
              :paged="false"
              :layout-key="typographyKey"
              :asset-url="assetUrl"
              :initial-target="chapterTarget"
              :focused-sentence-id="focusedSentence?.id"
              @ask-token="lookupToken"
              @focus-click="onFocusClick"
              @scroll-focus="onScrollFocus"
              @boundary="goChapter"
              @position="onPosition"
              @selection-menu="lookupSelection"
            >
              <template #note="{ translation }">
                <FocusNoteBody
                  v-if="translation"
                  :translation="translation"
                  :editable="Boolean(editableTarget)"
                  :draft="noteDraft"
                  :hint="noteHint"
                  @start="startEditing"
                  @input="editing.input"
                  @commit="commitNote"
                  @cancel="editing.cancel"
                />
              </template>
            </BookFlow>
          </div>
        </article>
      </section>
    </NSpin>

    <WordLookupPopover
      v-if="lookupAnchor"
      :anchor="lookupAnchor"
      :state="dictionaryLookup.state"
      @close="lookupAnchor = null"
      @settings="openLanguageResources"
      @ask-ai="askAiAboutToken"
    />
    <NDrawer
      :show="drawer !== null"
      :width="drawer === 'dictionary' ? 460 : 440"
      :style="{ maxWidth: '100vw' }"
      @update:show="!$event && (drawer = null)"
    >
      <NDrawerContent
        :title="{ glossary: '术语表', dictionary: '词典', search: '书内搜索' }[drawer ?? 'search']"
        closable
      >
        <GlossaryManager v-if="drawer === 'glossary'" :library-id="libraryId" />
        <DictionaryPanel
          v-else-if="drawer === 'dictionary'"
          :language="manifest?.source_lang"
          :book-id="libraryId"
          :book-title="bookTitle"
          can-ask-ai
          @ask-ai="askManualWord"
        />
        <BookSearch
          v-else-if="drawer === 'search'"
          :chapters="chapters"
          :load-chapter="(file: string) => loadChapter(libraryId, file)"
          @navigate="navigateSearch"
        />
      </NDrawerContent>
    </NDrawer>
  </main>
</template>

<style scoped>
.reader-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  color: var(--r-text-strong);
  background: var(--r-bg);
  overflow: hidden;
}
.reader-spin {
  flex: 1;
  min-height: 0;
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
  grid-template-columns: var(--reader-panel-width, 360px) minmax(0, 1fr);
}
.reader-grid--solo {
  grid-template-columns: minmax(0, 1fr);
}
.reader-pane {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--r-bg);
}
.reader-pane__inner {
  flex: 1;
  min-height: 0;
}
.resource-notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-bottom: 1px solid var(--r-border);
  padding: 9px 16px;
  color: var(--r-text-dim);
  background: var(--r-bar-bg);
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
@media (max-width: 960px) {
  .reader-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .reader-grid :deep(.ai-panel) {
    position: absolute;
    z-index: 5;
    inset: 0 auto 0 0;
    width: min(var(--reader-panel-width), 48vw);
    box-shadow: var(--shadow-md);
  }
}
</style>
