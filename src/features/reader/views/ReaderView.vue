<script setup lang="ts">
// 阅读主视图。只做编排：拉起数据层/会话层，把状态摆给各子组件。
// 数据加载 → useChapter；AI 问答 + 查询历史 → useReaderConversation；
// 正文/顶栏/AI 面板都拆成了 components/ 下的子组件。
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef } from "vue";
import { NButton, NEmpty, NSpin, NTooltip, useMessage } from "naive-ui";
import ReaderTopbar from "../components/ReaderTopbar.vue";
import ChapterContent from "../components/ChapterContent.vue";
import AiPanel from "../components/AiPanel.vue";
import { useChapter } from "../composables/useChapter";
import { useReaderConversation } from "../composables/useReaderConversation";
import { useReadingProgress } from "../composables/useReadingProgress";
import { useReaderTypographyStore } from "../../../stores/readerTypography";
import { useReaderPalette } from "../palette";
import type { ViewMode } from "../types";

const props = defineProps<{
  libraryId: string;
}>();

const message = useMessage();
const viewMode = ref<ViewMode>("bilingual");

// AI 面板折叠态：收起后正文占满整宽，右下角浮动按钮再唤出。
const panelCollapsed = ref(false);

const typography = useReaderTypographyStore();

// 阅读界面调色板（方案 A：整个阅读界面一套主题，随全局 theme 切换）。
// 挂到 .reader-shell 上，--r-* 自定义属性继承并穿透 scoped 样式到各子组件。
// 见 ../palette（teleport 出去的 NPopover/NSelect 浮层也复用同一份）。
const readerVars = useReaderPalette();

// 正文滚动容器（续读锚点定位 / 恢复都作用在它上）。
const paneRef = ref<HTMLElement | null>(null);

const conversation = useReaderConversation();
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
    // 切章后（首次打开由 onMounted 单独处理，见 initializing）回到章首并重挂监听。
    if (!initializing.value) {
      void nextTick().then(() => {
        if (paneRef.value) paneRef.value.scrollTop = 0;
        progress.attach();
        void progress.saveNow(); // 立即把「新章·章首」写进度，避免停留旧位置。
      });
    }
  },
});

const chapters = computed(() => manifest.value?.chapters ?? []);

// 首次打开期间置真：让 onChapterLoaded 跳过滚动重置，交给 onMounted 恢复上次位置。
const initializing = ref(true);

const progress = useReadingProgress(toRef(props, "libraryId"), {
  getScrollEl: () => paneRef.value,
  getChapterId: () => selectedChapterMeta.value?.id,
  onError: (msg) => message.error(msg),
});

// 章节滚动百分比（0–100 整数），供顶栏进度指示。
const progressPercent = computed(() => Math.round(progress.progress.value * 100));

// 相邻章导航：在目录里找当前章的前后一章文件，供键盘 ←/→ 切章。
const chapterIndex = computed(() =>
  chapters.value.findIndex((ch) => ch.file === currentChapterFile.value),
);
function goChapter(delta: number) {
  const next = chapters.value[chapterIndex.value + delta];
  if (next) currentChapterFile.value = next.file;
}

// 键盘导航：空格翻页（Shift 上翻），PageUp/Down 同理，Home/End 章首章尾，←/→ 切章。
// 焦点在输入框（AI 提问）时不拦截，让用户正常打字。
function onKeydown(e: KeyboardEvent) {
  const el = paneRef.value;
  const target = e.target as HTMLElement | null;
  if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) {
    return;
  }
  switch (e.key) {
    case " ":
      if (!el) return;
      e.preventDefault();
      el.scrollBy({ top: (e.shiftKey ? -1 : 1) * el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "PageDown":
      if (!el) return;
      e.preventDefault();
      el.scrollBy({ top: el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "PageUp":
      if (!el) return;
      e.preventDefault();
      el.scrollBy({ top: -el.clientHeight * 0.9, behavior: "smooth" });
      break;
    case "Home":
      e.preventDefault();
      progress.jumpTo("top");
      break;
    case "End":
      e.preventDefault();
      progress.jumpTo("bottom");
      break;
    case "ArrowLeft":
      e.preventDefault();
      goChapter(-1);
      break;
    case "ArrowRight":
      e.preventDefault();
      goChapter(1);
      break;
  }
}

const bookTitle = computed(() => manifest.value?.title ?? "正在打开书籍");

// 首次打开：先读续读进度 → 按其章节初始化 → 章节渲染后挂监听并滚回上次位置。
onMounted(async () => {
  const saved = await progress.loadSaved();
  await initialize(saved?.chapterId);
  await nextTick();
  progress.attach();
  if (saved) {
    progress.scrollToAnchor(saved.blockId, saved.scrollRatio);
  }
  // 首次打开的恢复已完成，之后的章节切换交给 onChapterLoaded 处理。
  initializing.value = false;
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <main class="reader-shell" :style="readerVars">
    <ReaderTopbar
      :book-title="bookTitle"
      :chapters="chapters"
      :progress-percent="progressPercent"
      v-model:view-mode="viewMode"
      v-model:current-chapter-file="currentChapterFile"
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
        :class="{ 'reader-grid--solo': panelCollapsed }"
        :aria-label="titleText"
      >
        <article ref="paneRef" class="reader-pane">
          <div class="reader-pane__inner" :style="typography.cssVars">
            <ChapterContent
              :blocks="blocks"
              :view-mode="viewMode"
              :library-id="libraryId"
              :current-block-id="progress.currentBlockId.value"
              :highlight="typography.prefs.highlightCurrentLine"
              @ask-token="conversation.askToken"
              @ask-sentence="conversation.askSentence"
            />
          </div>
        </article>

        <AiPanel
          v-show="!panelCollapsed"
          :messages="conversation.messages.value"
          :query-history="conversation.queryHistory.value"
          @ask="conversation.askQuestion"
        />

        <NTooltip trigger="hover" placement="left">
          <template #trigger>
            <NButton
              circle
              class="panel-toggle"
              :class="{ 'panel-toggle--collapsed': panelCollapsed }"
              @click="panelCollapsed = !panelCollapsed"
            >
              {{ panelCollapsed ? "‹" : "›" }}
            </NButton>
          </template>
          {{ panelCollapsed ? "展开 AI 面板" : "收起 AI 面板" }}
        </NTooltip>
      </section>
    </NSpin>
  </main>
</template>

<style scoped>
.reader-shell {
  height: 100vh;
  color: var(--r-text-strong, #f1efe7);
  background: var(--r-bg, #151716);
  overflow: hidden;
}

.reader-spin {
  height: calc(100vh - 78px);
}

.reader-spin :deep(.n-spin-content) {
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
  grid-template-columns: minmax(0, 1fr) 324px;
}

/* 折叠 AI 面板：正文占满整宽。 */
.reader-grid--solo {
  grid-template-columns: minmax(0, 1fr);
}

/* 折叠开关：贴在正文/面板交界处的圆钮，收起后钉在右缘。 */
.panel-toggle {
  position: absolute;
  top: 50%;
  right: 324px;
  transform: translate(50%, -50%);
  z-index: 5;
  color: var(--r-text-strong, #f1efe7);
  background: var(--r-input-bg, #262824);
  border: 1px solid var(--r-border, #3a3d37);
}

.panel-toggle--collapsed {
  right: 0;
  transform: translate(-50%, -50%);
}

.reader-pane {
  min-width: 0;
  border-right: 1px solid var(--r-border, #30332f);
  overflow: auto;
}

.reader-pane__inner {
  max-width: 760px;
  /* 正文列水平居中于滚动区（超宽窗口下不贴左）。 */
  margin: 0 auto;
  /* 上/下留固定，左右用排版偏好变量（默认 24px，见 readerTypography store）。 */
  padding: 34px var(--reader-page-padding, 24px) 80px;
}

@media (max-width: 960px) {
  .reader-grid {
    grid-template-columns: 1fr;
    grid-template-rows: minmax(0, 1fr) 360px;
  }

  /* 窄屏折叠：下方面板行收起，正文占满高度。 */
  .reader-grid--solo {
    grid-template-rows: minmax(0, 1fr);
  }

  .reader-pane {
    border-right: 0;
    border-bottom: 1px solid var(--r-border, #30332f);
  }

  /* 窄屏下面板在底部，开关改钉右下角。 */
  .panel-toggle,
  .panel-toggle--collapsed {
    top: auto;
    right: 16px;
    bottom: 372px;
    transform: none;
  }

  .panel-toggle--collapsed {
    bottom: 16px;
  }
}

@media (max-width: 680px) {
  .reader-spin {
    height: calc(100vh - 116px);
  }

  .reader-pane__inner {
    padding: 24px var(--reader-page-padding) 60px;
  }
}
</style>
