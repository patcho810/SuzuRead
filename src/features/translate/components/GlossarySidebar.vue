<script setup lang="ts">
// 左侧术语栏：本书编辑期的常用参考（原文 → 译名 + 备注）。
// 数据经 translateSession store（editor.glossary sidecar），增/删/改都置 dirty 走现有 debounce 落盘。
// 风格对齐阅读页侧栏：近色阶底 + 单条 border-right + 无卡片描边。
import { computed, ref } from "vue";
import { NButton, NInput, NEmpty, NScrollbar } from "naive-ui";
import type { GlossaryEntry } from "../../../types/editor";

const props = defineProps<{
  entries: GlossaryEntry[];
}>();

const emit = defineEmits<{
  (e: "add"): void;
  (e: "update", id: string, patch: Partial<Omit<GlossaryEntry, "id">>): void;
  (e: "remove", id: string): void;
}>();

// 搜索过滤：匹配术语原文 / 读音 / 译名（大小写不敏感）。
const query = ref("");

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return props.entries;
  return props.entries.filter((e) => {
    return (
      e.term.toLowerCase().includes(q) ||
      (e.reading ?? "").toLowerCase().includes(q) ||
      e.gloss.toLowerCase().includes(q)
    );
  });
});
</script>

<template>
  <aside class="glossary">
    <div class="gl-head">
      <span class="gl-title">术语</span>
      <NButton size="tiny" secondary @click="emit('add')">＋ 新增</NButton>
    </div>

    <NInput
      v-model:value="query"
      size="small"
      class="gl-search"
      placeholder="搜索术语 / 读音 / 译名"
      clearable
    />

    <NScrollbar class="gl-list">
      <NEmpty
        v-if="filtered.length === 0"
        :description="entries.length === 0 ? '还没有术语，点「新增」添加' : '没有匹配的术语'"
        class="gl-empty"
      />
      <div
        v-for="entry in filtered"
        :key="entry.id"
        class="gl-item"
      >
        <div class="gl-item__row">
          <NInput
            size="small"
            :value="entry.term"
            placeholder="原文"
            @update:value="(v) => emit('update', entry.id, { term: v })"
          />
          <NButton
            size="tiny"
            quaternary
            class="gl-remove"
            title="删除该术语"
            @click="emit('remove', entry.id)"
          >
            ✕
          </NButton>
        </div>
        <NInput
          size="small"
          :value="entry.reading ?? ''"
          placeholder="读音（可选）"
          @update:value="(v) => emit('update', entry.id, { reading: v || null })"
        />
        <NInput
          size="small"
          :value="entry.gloss"
          placeholder="译名"
          @update:value="(v) => emit('update', entry.id, { gloss: v })"
        />
        <NInput
          size="small"
          type="textarea"
          :value="entry.note ?? ''"
          placeholder="备注（可选）"
          :autosize="{ minRows: 1, maxRows: 3 }"
          @update:value="(v) => emit('update', entry.id, { note: v || null })"
        />
      </div>
    </NScrollbar>
  </aside>
</template>

<style scoped>
.glossary {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  border-right: 1px solid var(--r-border, #30332f);
  background: var(--r-panel-bg, #181a19);
}

.gl-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 14px 14px 8px;
}

.gl-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--r-text-strong, #f1efe7);
}

.gl-search {
  margin: 0 14px 10px;
  width: auto;
}

.gl-list {
  flex: 1;
  min-height: 0;
}

.gl-empty {
  margin: 40px 12px;
}

.gl-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px 14px;
  border-top: 1px solid color-mix(in srgb, var(--r-border, #30332f) 60%, transparent);
}

.gl-item__row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.gl-item__row :deep(.n-input) {
  flex: 1;
}

.gl-remove {
  flex: none;
  color: var(--r-text-faint, #8f8c84);
}
</style>
