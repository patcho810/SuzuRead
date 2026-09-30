<script setup lang="ts">
import { computed, ref } from "vue";
import { ArrowUpRight, ChevronDown, Clock3, Library, RotateCw, Search, Trash2 } from "@lucide/vue";
import { NInput, NPopconfirm, NSpin } from "naive-ui";
import type { HistoryKind } from "../../api/history";
import RichText from "../assistant/components/RichText.vue";
import { historySourceRoute } from "./historyLocation";
import { useQueryHistory } from "./useQueryHistory";

const {
  query,
  kind,
  items,
  nextCursor,
  loading,
  error,
  removing,
  reload,
  loadMore,
  remove,
  retry,
} = useQueryHistory();
const expanded = ref<number | null>(null);
const filtered = computed(() => Boolean(query.value.trim()) || kind.value !== "all");
const tabs: { value: HistoryKind | "all"; label: string }[] = [
  { value: "all", label: "全部" },
  { value: "word", label: "查词" },
  { value: "sentence", label: "句子" },
  { value: "question", label: "问答" },
];
const labels: Record<HistoryKind, string> = { word: "查词", sentence: "句子", question: "问答" };
const dateFormat = new Intl.DateTimeFormat("zh-CN", {
  month: "2-digit",
  day: "2-digit",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});
function formatTime(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : dateFormat.format(date);
}
function preview(value: string | null) {
  return (
    value
      ?.replace(/[#*_`>]/g, "")
      .replace(/\s+/g, " ")
      .slice(0, 180) || "暂无结果内容"
  );
}
</script>

<template>
  <div class="history-view route-view">
    <header class="history-heading">
      <div>
        <h1 class="view-title">历史记录</h1>
        <p class="view-description">回顾查词、句子解析与 AI 问答，随时回到原文</p>
      </div>
      <button class="surface-button" type="button" :disabled="loading" @click="reload">
        <RotateCw :size="15" />刷新
      </button>
    </header>

    <div class="history-toolbar">
      <NInput
        v-model:value="query"
        clearable
        :maxlength="200"
        class="history-search"
        placeholder="搜索原文、回答或书名"
        aria-label="搜索历史记录"
      >
        <template #prefix><Search :size="16" /></template>
      </NInput>
      <div class="history-tabs" role="group" aria-label="历史类型">
        <button
          v-for="tab in tabs"
          :key="tab.value"
          type="button"
          :aria-pressed="kind === tab.value"
          @click="kind = tab.value"
        >
          {{ tab.label }}
        </button>
      </div>
    </div>

    <div v-if="error" class="history-error" role="alert">
      <span>{{ error }}</span>
      <button type="button" :disabled="loading" @click="retry">重试</button>
    </div>
    <div
      v-if="loading && !items.length"
      class="history-loading"
      role="status"
      aria-label="正在读取历史记录"
    >
      <NSpin size="small" />正在读取历史记录…
    </div>

    <section v-else-if="!items.length && !error" class="history-empty">
      <Clock3 :size="30" />
      <h2>{{ filtered ? "没有找到匹配的记录" : "还没有保存的查询" }}</h2>
      <p>
        {{
          filtered
            ? "试试其他关键词，或切换到全部类型。"
            : "成功查词或完成一次 AI 回答后，结果会自动保存在这里。"
        }}
      </p>
      <button
        v-if="filtered"
        class="surface-button"
        type="button"
        @click="
          query = '';
          kind = 'all';
        "
      >
        清除筛选
      </button>
      <RouterLink v-else class="surface-button surface-button--primary" :to="{ name: 'library' }"
        ><Library :size="16" />前往书架</RouterLink
      >
    </section>

    <ol v-else class="history-list" aria-label="查询历史">
      <li v-for="item in items" :key="item.id" class="history-entry">
        <div class="entry-meta">
          <span class="entry-kind">{{ labels[item.kind] ?? item.kind }}</span>
          <span>{{ item.origin === "dictionary" ? "离线词典" : "AI" }}</span>
          <time :datetime="item.createdAt">{{ formatTime(item.createdAt) }}</time>
        </div>
        <button
          class="entry-toggle"
          type="button"
          :aria-expanded="expanded === item.id"
          :aria-controls="'history-detail-' + item.id"
          @click="expanded = expanded === item.id ? null : item.id"
        >
          <span
            >{{ item.text }}<small v-if="item.phonetic">{{ item.phonetic }}</small></span
          >
          <ChevronDown :size="17" :class="{ rotated: expanded === item.id }" />
        </button>
        <p v-if="expanded !== item.id" class="entry-preview">{{ preview(item.translation) }}</p>
        <div v-else :id="'history-detail-' + item.id" class="entry-detail">
          <blockquote v-if="item.context && item.context !== item.text">
            {{ item.context }}
          </blockquote>
          <RichText v-if="item.origin === 'ai'" :text="item.translation ?? ''" />
          <p v-else class="dictionary-answer">{{ item.translation }}</p>
        </div>
        <footer class="entry-footer">
          <span class="entry-source"
            >{{ item.sourceTitle ?? "未关联来源"
            }}<template v-if="item.chapterTitle"> · {{ item.chapterTitle }}</template></span
          >
          <div class="entry-actions">
            <RouterLink
              v-if="historySourceRoute(item)"
              :to="historySourceRoute(item)!"
              class="source-link"
              >回到原文<ArrowUpRight :size="14"
            /></RouterLink>
            <span v-else class="source-unavailable">来源已不可用</span>
            <NPopconfirm
              positive-text="删除"
              negative-text="保留"
              @positive-click="remove(item.id)"
            >
              <template #trigger
                ><button
                  class="delete-button"
                  type="button"
                  :disabled="removing.has(item.id)"
                  :aria-label="'删除记录：' + item.text.slice(0, 30)"
                >
                  <Trash2 :size="15" /></button
              ></template>
              删除这条查询记录？已保存的书籍和工程不受影响。
            </NPopconfirm>
          </div>
        </footer>
      </li>
    </ol>
    <div v-if="nextCursor !== null" class="history-pagination">
      <button type="button" class="surface-button" :disabled="loading" @click="loadMore">
        {{ loading ? "正在加载…" : "加载更多" }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.history-heading,
.history-toolbar,
.entry-footer,
.entry-actions,
.entry-meta {
  display: flex;
  align-items: center;
  gap: 16px;
}
.history-heading,
.history-toolbar,
.entry-footer {
  justify-content: space-between;
}
.history-heading > button {
  flex-shrink: 0;
}
.history-toolbar {
  margin: 24px 0 0;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border);
}
.history-search {
  max-width: 400px;
}
.history-tabs {
  display: flex;
  gap: 2px;
  padding: 3px;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  flex-shrink: 0;
}
.history-tabs button {
  min-width: 52px;
  min-height: 32px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  font: inherit;
  font-size: 12px;
}
.history-tabs button[aria-pressed="true"] {
  color: var(--accent);
  background: var(--surface);
  font-weight: 600;
}
.history-empty,
.history-loading {
  min-height: 280px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--text-muted);
  text-align: center;
}
.history-empty h2 {
  margin: 8px 0 0;
  font-size: 18px;
  color: var(--text);
}
.history-empty p {
  margin: 0 0 12px;
  font-size: 13px;
}
.history-list {
  list-style: none;
  padding: 0;
  margin: 0;
}
.history-entry {
  padding: 24px 0;
  border-bottom: 1px solid var(--border);
  min-width: 0;
}
.entry-meta {
  gap: 12px;
  color: var(--text-muted);
  font-size: 11px;
}
.entry-meta time {
  margin-left: auto;
}
.entry-kind {
  color: var(--accent);
  font-weight: 600;
}
.entry-toggle {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 20px;
  width: 100%;
  padding: 12px 0 8px;
  border: 0;
  background: transparent;
  text-align: left;
  color: var(--text);
  cursor: pointer;
  font: inherit;
  font-size: 16px;
  line-height: 1.7;
  overflow-wrap: anywhere;
}
.entry-toggle > span {
  min-width: 0;
}
.entry-toggle svg {
  flex-shrink: 0;
  margin-top: 7px;
}
.entry-toggle small {
  margin-left: 10px;
  color: var(--text-muted);
  font-size: 12px;
  font-weight: 400;
}
.rotated {
  transform: rotate(180deg);
}
.entry-preview {
  margin: 0 0 14px;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.8;
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.entry-detail {
  --r-accent: var(--accent);
  --r-text-dim: var(--text-muted);
  --r-border: var(--border);
  margin: 8px 0 18px;
  padding: 16px;
  background: var(--surface-muted);
  border-radius: var(--radius-sm);
  font-size: 14px;
  line-height: 1.9;
  overflow-wrap: anywhere;
}
.entry-detail blockquote {
  margin: 0 0 16px;
  padding-left: 12px;
  border-left: 2px solid var(--border-strong);
  color: var(--text-muted);
}
.dictionary-answer {
  white-space: pre-wrap;
  margin: 0;
}
.entry-footer {
  font-size: 12px;
  color: var(--text-muted);
}
.entry-source {
  min-width: 0;
  overflow-wrap: anywhere;
}
.entry-actions {
  gap: 12px;
  flex-shrink: 0;
}
.source-link {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  color: var(--accent);
}
.delete-button {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
}
.delete-button:hover {
  color: var(--danger);
  background: var(--surface-muted);
}
.history-error {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 0;
  color: var(--danger);
  overflow-wrap: anywhere;
}
.history-error button {
  border: 0;
  background: transparent;
  color: inherit;
  text-decoration: underline;
  cursor: pointer;
  flex-shrink: 0;
}
.history-pagination {
  display: flex;
  justify-content: center;
  padding: 24px;
}
button:focus-visible,
a:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 3px;
}
@media (max-width: 680px) {
  .history-toolbar {
    align-items: stretch;
    flex-direction: column;
  }
  .history-search {
    max-width: none;
  }
  .history-tabs button {
    flex: 1;
    min-height: 40px;
  }
  .entry-footer {
    align-items: flex-start;
    flex-direction: column;
    gap: 8px;
  }
  .delete-button {
    width: 40px;
    height: 40px;
  }
}
</style>
