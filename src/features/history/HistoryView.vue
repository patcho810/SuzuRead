<script setup lang="ts">
import { Clock3, Library, Search } from "@lucide/vue";
import { NInput } from "naive-ui";
import { useRouter } from "vue-router";
const router = useRouter();
</script>

<template>
  <div class="history-view route-view">
    <header>
      <h1 class="view-title">历史</h1>
      <p class="view-description">最近打开的书籍、查词与翻译活动会集中显示在这里。</p>
    </header>
    <div class="history-toolbar">
      <NInput disabled class="history-search" placeholder="搜索历史记录"
        ><template #prefix><Search :size="17" /></template
      ></NInput>
      <div class="history-tabs" role="tablist" aria-label="历史类型">
        <button type="button" role="tab" aria-selected="true">全部</button
        ><button type="button" role="tab" aria-selected="false">阅读</button
        ><button type="button" role="tab" aria-selected="false">查词</button>
      </div>
    </div>
    <section class="history-empty">
      <span><Clock3 :size="33" /></span>
      <h2>还没有历史记录</h2>
      <p>打开一本书开始阅读后，最近活动会在这里按时间整理。</p>
      <button
        class="surface-button surface-button--primary"
        type="button"
        @click="router.push({ name: 'library' })"
      >
        <Library :size="16" />前往书架
      </button>
    </section>
  </div>
</template>

<style scoped>
.history-toolbar {
  min-height: 64px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  margin: 28px 0 12px;
  border-top: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
}
.history-search {
  width: min(360px, 52vw);
}
.history-tabs {
  display: flex;
  gap: 2px;
  padding: 3px;
  border-radius: 8px;
  background: var(--surface-muted);
}
.history-tabs button {
  min-width: 52px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  color: var(--text-muted);
  background: transparent;
  font-size: 11px;
  cursor: pointer;
}
.history-tabs button[aria-selected="true"] {
  color: var(--text);
  background: var(--surface-raised);
  box-shadow: var(--shadow-sm);
}
.history-empty {
  min-height: 350px;
  display: grid;
  justify-items: center;
  align-content: center;
  text-align: center;
}
.history-empty > span {
  width: 70px;
  height: 70px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
}
.history-empty h2 {
  margin: 18px 0 7px;
  font-size: 20px;
}
.history-empty p {
  margin: 0 0 20px;
  color: var(--text-muted);
}
.history-empty button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
}
</style>
