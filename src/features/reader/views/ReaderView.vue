<script setup lang="ts">
// 阅读主视图。只做编排：拉起数据层/会话层，把状态摆给各子组件。
// 数据加载 → useChapter；AI 问答 + 查询历史 → useReaderConversation；
// 正文/顶栏/AI 面板都拆成了 components/ 下的子组件。
import { computed, onMounted, ref, toRef } from "vue";
import { NEmpty, NSpin, useMessage } from "naive-ui";
import ReaderTopbar from "../components/ReaderTopbar.vue";
import ChapterContent from "../components/ChapterContent.vue";
import AiPanel from "../components/AiPanel.vue";
import { useChapter } from "../composables/useChapter";
import { useReaderConversation } from "../composables/useReaderConversation";
import type { ViewMode } from "../types";

const props = defineProps<{
  libraryId: string;
}>();

const message = useMessage();
const viewMode = ref<ViewMode>("bilingual");

const conversation = useReaderConversation();
const {
  manifest,
  chapter,
  loading,
  chapterLoading,
  titleText,
  blocks,
  initialize,
} = useChapter(toRef(props, "libraryId"), {
  onError: (msg) => message.error(msg),
  onChapterLoaded: () => conversation.resetForChapter(),
});

const bookTitle = computed(() => manifest.value?.title ?? "正在打开书籍");

onMounted(initialize);
</script>

<template>
  <main class="reader-shell">
    <ReaderTopbar :book-title="bookTitle" v-model:view-mode="viewMode" />

    <NSpin :show="loading || chapterLoading" class="reader-spin">
      <section v-if="!loading && !chapter" class="reader-empty">
        <NEmpty description="没有可阅读的章节" />
      </section>

      <section v-else class="reader-grid" :aria-label="titleText">
        <article class="reader-pane">
          <div class="reader-pane__inner">
            <ChapterContent
              :blocks="blocks"
              :view-mode="viewMode"
              @ask-token="conversation.askToken"
              @ask-sentence="conversation.askSentence"
            />
          </div>
        </article>

        <AiPanel
          :messages="conversation.messages.value"
          :query-history="conversation.queryHistory.value"
          @ask="conversation.askQuestion"
        />
      </section>
    </NSpin>
  </main>
</template>

<style scoped>
.reader-shell {
  height: 100vh;
  color: #f1efe7;
  background: #151716;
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
  height: 100%;
  display: grid;
  grid-template-columns: minmax(0, 1fr) 324px;
}

.reader-pane {
  min-width: 0;
  border-right: 1px solid #30332f;
  overflow: auto;
}

.reader-pane__inner {
  max-width: 760px;
  padding: 34px 24px 80px;
}

@media (max-width: 960px) {
  .reader-grid {
    grid-template-columns: 1fr;
    grid-template-rows: minmax(0, 1fr) 360px;
  }

  .reader-pane {
    border-right: 0;
    border-bottom: 1px solid #30332f;
  }
}

@media (max-width: 680px) {
  .reader-spin {
    height: calc(100vh - 116px);
  }

  .reader-pane__inner {
    padding: 24px 18px 60px;
  }
}
</style>
