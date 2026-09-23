<script setup lang="ts">
import { Clock3, Library, Search } from "@lucide/vue";
import { NInput } from "naive-ui";
import { useRouter } from "vue-router";
const router = useRouter();
</script>

<template>
  <div class="history-view route-view">
    <header>
      <h1 class="view-title">历史记录</h1>
      <p class="view-description">最近打开的书籍、查词记录与翻译活动将汇总在此</p>
    </header>

    <div class="history-toolbar">
      <div class="search-wrapper">
        <NInput disabled class="history-search" placeholder="搜索历史记录...">
          <template #prefix><Search :size="16" class="search-icon" /></template>
        </NInput>
      </div>
      <div class="history-tabs" role="tablist" aria-label="历史类型">
        <button type="button" role="tab" aria-selected="true" class="active">全部</button>
        <button type="button" role="tab" aria-selected="false">阅读</button>
        <button type="button" role="tab" aria-selected="false">查词</button>
      </div>
    </div>

    <section class="history-empty">
      <div class="history-empty__card">
        <div class="history-empty__icon-wrap">
          <Clock3 :size="32" />
        </div>
        <h2>暂无历史记录</h2>
        <p>在书架中挑选书籍开始沉浸阅读后，阅读进度与查词记录将自动保存。</p>
        <button
          class="surface-button surface-button--primary empty-go-btn"
          type="button"
          @click="router.push({ name: 'library' })"
        >
          <Library :size="16" />
          <span>前往书架</span>
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.history-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin: 24px 0 28px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--border);
}

.search-wrapper {
  flex: 1;
  max-width: 360px;
}

.search-icon {
  color: var(--text-faint);
}

.history-tabs {
  display: flex;
  gap: 2px;
  padding: 3px;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  border: 1px solid var(--border);
}

.history-tabs button {
  min-width: 52px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  color: var(--text-muted);
  background: transparent;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all var(--transition-base);
}

.history-tabs button:hover {
  color: var(--text);
}

.history-tabs button.active,
.history-tabs button[aria-selected="true"] {
  color: var(--accent);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  font-weight: 600;
}

.history-empty {
  padding: 60px 0;
  display: grid;
  place-items: center;
}

.history-empty__card {
  max-width: 420px;
  padding: 40px 32px;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-sm);
}

.history-empty__icon-wrap {
  width: 64px;
  height: 64px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  color: var(--accent);
  background: var(--accent-soft);
  margin-bottom: 18px;
}

.history-empty h2 {
  margin: 0 0 8px;
  font-size: 18px;
  font-weight: 700;
  color: var(--text);
}

.history-empty p {
  margin: 0 0 24px;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.empty-go-btn {
  padding: 0 20px;
  height: 38px;
}

@media (max-width: 760px) {
  .history-toolbar {
    flex-direction: column;
    align-items: stretch;
  }
  .search-wrapper {
    max-width: 100%;
  }
}
</style>
