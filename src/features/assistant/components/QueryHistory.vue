<script setup lang="ts">
// 查询历史列表：点词/句后追加的记录。目前是内存态（切章即清），
// 落库同步到词库/历史表留后续接入（W4/W5）。
import type { QueryItem } from "../composables/useAssistantConversation";

defineProps<{
  items: QueryItem[];
}>();
</script>

<template>
  <section class="history-panel">
    <div class="history-head">
      <div>
        <strong>查询记录 · {{ items.length }}</strong>
        <span>稍后会同步到词库和历史表</span>
      </div>
      <button type="button" aria-label="刷新查询记录">↻</button>
    </div>

    <div v-if="items.length === 0" class="history-empty">
      点击正文里的词或句子，记录会出现在这里。
    </div>
    <ul v-else class="history-list">
      <li v-for="item in items" :key="item.id">
        <div>
          <strong>{{ item.term }}</strong>
          <span v-if="item.phonetic">{{ item.phonetic }}</span>
          <p>{{ item.meaning }}</p>
        </div>
        <aside>
          <em>{{ item.kind }}</em>
          <span>{{ item.createdAt }}</span>
        </aside>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.history-panel {
  min-height: 0;
  padding: 18px;
  overflow: hidden;
}

.history-head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  color: var(--r-text-dim, #c7c3b8);
}

.history-head div {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.history-head span,
.history-empty,
.history-list aside span {
  color: var(--r-text-faint, #8f8c84);
  font-size: 12px;
}

.history-head button {
  width: 30px;
  height: 30px;
  border: 1px solid var(--r-input-border, #505148);
  border-radius: 10px;
  color: var(--r-text, #f3f1ea);
  background: var(--r-input-bg, #262824);
  font-size: 20px;
  cursor: pointer;
}

.history-empty {
  margin-top: 18px;
  line-height: 1.6;
}

.history-list {
  list-style: none;
  margin: 16px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-height: 160px;
  overflow: auto;
}

.history-list li {
  display: flex;
  justify-content: space-between;
  gap: 12px;
}

.history-list strong {
  color: var(--r-text, #f3f1ea);
}

.history-list div > span {
  margin-left: 6px;
  color: var(--r-accent, #aaa3e9);
  font-size: 12px;
}

.history-list p {
  margin: 3px 0 0;
  color: var(--r-text-dim, #c7c3b8);
  line-height: 1.4;
}

.history-list aside {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 4px;
}

.history-list em {
  min-width: 28px;
  border-radius: 6px;
  padding: 2px 5px;
  color: var(--r-chip-text, #dcd6ff);
  background: var(--r-chip-bg, #39248b);
  font-style: normal;
  font-size: 12px;
  text-align: center;
}
</style>
