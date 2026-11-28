<script setup lang="ts">
import { ArrowUpRight, BookMarked, Search, X } from "@lucide/vue";
import { NInput, NSpin } from "naive-ui";
import type { HistoryRecord } from "../../api/history";
import { historySourceRoute } from "./historyLocation";
import { useQueryHistory } from "./useQueryHistory";

const { query, items, nextCursor, loading, error, reload, loadMore, remove } = useQueryHistory();

const dateFormat = new Intl.DateTimeFormat("zh-CN", { month: "numeric", day: "numeric" });
function formatDate(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "" : dateFormat.format(date);
}

/** Stored dictionary text is "headword（reading）\nglosses…"; show the first gloss line. */
function gloss(item: HistoryRecord) {
  const lines = (item.translation ?? "").split("\n").filter((line) => line.trim());
  return lines[1] ?? lines[0] ?? "";
}
</script>

<template>
  <div class="lookups route-view">
    <header class="lookups-head">
      <h1 class="view-title">查词记录</h1>
      <NInput
        v-model:value="query"
        clearable
        :maxlength="200"
        class="lookups-search"
        placeholder="搜索词语、释义或书名"
        aria-label="搜索查词记录"
      >
        <template #prefix><Search :size="15" /></template>
      </NInput>
    </header>

    <div v-if="error" class="lookups-error" role="alert">
      {{ error }}<button type="button" @click="reload">重试</button>
    </div>

    <div v-if="loading && !items.length" class="lookups-state"><NSpin size="small" /></div>

    <section v-else-if="!items.length" class="lookups-state">
      <BookMarked :size="28" />
      <p>
        {{ query.trim() ? "没有匹配的记录" : "阅读时查过的词会自动记在这里，点击可以回到原句。" }}
      </p>
    </section>

    <ol v-else class="lookups-list">
      <li v-for="item in items" :key="item.id">
        <RouterLink
          v-if="historySourceRoute(item)"
          :to="historySourceRoute(item)!"
          class="lookup"
          :title="item.context ?? undefined"
        >
          <span class="lookup__word"
            >{{ item.text }}<small v-if="item.phonetic">{{ item.phonetic }}</small></span
          >
          <span class="lookup__gloss">{{ gloss(item) }}</span>
          <span class="lookup__source">
            {{ item.sourceTitle ?? "" }} · {{ formatDate(item.createdAt) }}
            <ArrowUpRight :size="13" />
          </span>
        </RouterLink>
        <div v-else class="lookup lookup--orphan">
          <span class="lookup__word">{{ item.text }}</span>
          <span class="lookup__gloss">{{ gloss(item) }}</span>
          <span class="lookup__source">原书已移除</span>
        </div>
        <button
          class="lookup__remove"
          type="button"
          :aria-label="`删除 ${item.text}`"
          @click="remove(item.id)"
        >
          <X :size="14" />
        </button>
      </li>
    </ol>

    <div v-if="nextCursor !== null" class="lookups-more">
      <button type="button" class="surface-button" :disabled="loading" @click="loadMore">
        {{ loading ? "正在加载…" : "加载更多" }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.lookups-head {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 24px;
}
.lookups-head .view-title {
  flex: 1;
}
.lookups-search {
  width: 260px;
}
.lookups-error {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
  color: var(--danger);
  font-size: 13px;
}
.lookups-error button {
  border: 0;
  padding: 0;
  color: var(--accent);
  background: none;
  cursor: pointer;
}
.lookups-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 80px 0;
  color: var(--text-muted);
  font-size: 13px;
}
.lookups-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.lookups-list li {
  position: relative;
  border-bottom: 1px solid var(--border);
}
.lookup {
  display: grid;
  grid-template-columns: minmax(120px, 0.8fr) minmax(0, 2fr) auto;
  align-items: baseline;
  gap: 20px;
  padding: 12px 40px 12px 8px;
  border-radius: var(--radius-sm);
  color: var(--text);
  text-decoration: none;
  transition: background var(--transition-base);
}
a.lookup:hover {
  background: var(--surface-muted);
}
.lookup__word {
  font-family: var(--font-reader);
  font-size: 17px;
  font-weight: 600;
}
.lookup__word small {
  margin-left: 8px;
  color: var(--text-muted);
  font: 12px var(--font-ui);
}
.lookup__gloss {
  overflow: hidden;
  color: var(--text-muted);
  font-size: 13px;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.lookup__source {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--text-faint);
  font-size: 12px;
  white-space: nowrap;
}
.lookup--orphan .lookup__word {
  color: var(--text-muted);
}
.lookup__remove {
  position: absolute;
  top: 50%;
  right: 8px;
  width: 24px;
  height: 24px;
  display: grid;
  place-items: center;
  transform: translateY(-50%);
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
  background: none;
  opacity: 0;
  cursor: pointer;
}
li:hover .lookup__remove,
.lookup__remove:focus-visible {
  opacity: 1;
}
.lookup__remove:hover {
  color: var(--danger);
  background: var(--surface-muted);
}
.lookups-more {
  display: flex;
  justify-content: center;
  padding: 24px 0;
}
@media (max-width: 760px) {
  .lookup {
    grid-template-columns: 1fr;
    gap: 2px;
  }
}
</style>
