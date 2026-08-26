<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef } from "vue";
import { useRouter } from "vue-router";
import { Bot } from "@lucide/vue";
import { NEmpty, NSpin, useMessage } from "naive-ui";
import ReaderTopbar from "../components/ReaderTopbar.vue";
import ChapterContent from "../components/ChapterContent.vue";
import AiPanel from "../components/AiPanel.vue";
import WordLookupPopover from "../components/WordLookupPopover.vue";
import { useChapter } from "../composables/useChapter";
import { useAssistantConversation } from "../../assistant/composables/useAssistantConversation";
import { useDictionaryLookup } from "../composables/useDictionaryLookup";
import { useRuntimeTokenization } from "../composables/useRuntimeTokenization";
import { useReadingProgress } from "../composables/useReadingProgress";
import { useReadingTypographyStore } from "../../../stores/readingTypography";
import { useReaderPanelsStore } from "../stores/readerPanels";
import { useReadingPalette } from "../../../theme/useReadingPalette";
import type { TokenAnchor, ViewMode } from "../types";
import type { Sentence, Token } from "../../../types/srpkg";

const props = defineProps<{ libraryId: string }>();
const message = useMessage();
const router = useRouter();
const viewMode = ref<ViewMode>("bilingual");
const typography = useReadingTypographyStore();
const panels = useReaderPanelsStore();
const readerVars = useReadingPalette();
const paneRef = ref<HTMLElement | null>(null);
const conversation = useAssistantConversation();
const initializing = ref(true);
const lookupAnchor = ref<TokenAnchor | null>(null);

const {
  manifest,
  chapter,
  loading,
  chapterLoading,
  titleText,
  blocks,
  currentChapterFile,
  selectedChapterMeta,
  initialize,
} = useChapter(toRef(props, "libraryId"), {
  onError: (msg) => message.error(msg),
  onChapterLoaded: () => {
    conversation.resetForChapter();
    lookupAnchor.value = null;
    if (!initializing.value) {
      void nextTick().then(() => {
        if (paneRef.value) paneRef.value.scrollTop = 0;
        progress.attach();
        void progress.saveNow();
      });
    }
  },
});

const runtimeTokenization = useRuntimeTokenization(manifest, chapter);
const dictionaryLookup = useDictionaryLookup();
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

function openLanguageResources() {
  closeLookup();
  void router.push({ name: "settings", query: { section: "resources" } });
}

function goChapter(delta: number) {
  const next = chapters.value[chapterIndex.value + delta];
  if (next) currentChapterFile.value = next.file;
}

function onReaderScroll() {
  if (lookupAnchor.value) closeLookup();
}

function onKeydown(event: KeyboardEvent) {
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
  const saved = await progress.loadSaved();
  await initialize(saved?.chapterId);
  await nextTick();
  progress.attach();
  if (saved) progress.scrollToAnchor(saved.blockId, saved.scrollRatio);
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
      @back="goBackToLibrary"
      @toggle-ai="toggleAiPanel"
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
            <span>安装日语分词资源后，正文词语即可点击查询。</span>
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

          <div class="reader-pane__inner" :style="typography.cssVars">
            <ChapterContent
              :blocks="blocks"
              :view-mode="viewMode"
              :library-id="libraryId"
              :current-block-id="progress.currentBlockId.value"
              :highlight="typography.prefs.highlightCurrentLine"
              @ask-token="lookupToken"
              @ask-sentence="conversation.askSentence"
            />
          </div>
        </article>

        <AiPanel
          v-if="sidePanelOpen"
          :messages="conversation.messages.value"
          :width="panels.prefs.aiWidth"
          @ask="conversation.askQuestion"
          @close="panels.prefs.aiOpen = false"
          @update:width="panels.setAiWidth"
        />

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
      @close="closeLookup"
      @settings="openLanguageResources"
    />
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
