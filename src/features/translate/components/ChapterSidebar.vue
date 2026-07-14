<script setup lang="ts">
// 左栏：章列表 + 每章徽标（未译句数 / issue 数）。点击切章。
// 计数只针对当前载入的章能精确（editor sidecar 按 id 键控，跨章统计需读全部章内容，
// MVP 只用 sidecar 里已有的稀疏状态 + 当前章即时统计，够导航提示用）。
import { computed } from "vue";
import { NScrollbar } from "naive-ui";
import type { ChapterMeta } from "../../../types/srpkg";
import type { ValidationIssue } from "../../../types/editor";

const props = defineProps<{
  chapters: ChapterMeta[];
  currentFile: string | null;
  /** 全部 issue（按 chapterFile 分组统计角标）。 */
  issues: ValidationIssue[];
}>();

const emit = defineEmits<{ (e: "select", file: string): void }>();

// 每章 issue 数：从 lastValidation 按 chapterFile 归组。
const issueCountByFile = computed(() => {
  const map = new Map<string, number>();
  for (const i of props.issues) {
    map.set(i.chapterFile, (map.get(i.chapterFile) ?? 0) + 1);
  }
  return map;
});
</script>

<template>
  <aside class="chapter-sidebar">
    <div class="cs-title">章节</div>
    <NScrollbar class="cs-scroll">
      <ul class="cs-list">
        <li
          v-for="ch in chapters"
          :key="ch.file"
          class="cs-item"
          :class="{ 'cs-item--active': ch.file === currentFile }"
          @click="emit('select', ch.file)"
        >
          <span class="cs-item__title">{{ ch.title || ch.id }}</span>
          <span
            v-if="issueCountByFile.get(ch.file)"
            class="cs-badge cs-badge--issue"
            :title="`${issueCountByFile.get(ch.file)} 个待处理问题`"
          >
            {{ issueCountByFile.get(ch.file) }}
          </span>
        </li>
      </ul>
      <p v-if="chapters.length === 0" class="cs-empty">无章节</p>
    </NScrollbar>
  </aside>
</template>

<style scoped>
.chapter-sidebar {
  display: flex;
  flex-direction: column;
  height: 100%;
  border-right: 1px solid var(--r-border, #30332f);
  background: var(--r-bar-bg, #171918);
}
.cs-title {
  padding: 14px 16px 10px;
  font-size: 13px;
  font-weight: 600;
  color: var(--r-text-dim, #bebbb1);
  letter-spacing: 0.5px;
}
.cs-scroll {
  flex: 1;
}
.cs-list {
  list-style: none;
  margin: 0;
  padding: 0 8px 12px;
}
.cs-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 6px;
  cursor: pointer;
  color: var(--r-text, #f3f1ea);
  font-size: 14px;
  transition: background 0.12s ease;
}
.cs-item:hover {
  background: var(--r-highlight, rgba(120, 110, 200, 0.16));
}
.cs-item--active {
  background: var(--r-highlight, rgba(120, 110, 200, 0.16));
  color: var(--r-accent, #8577e8);
  font-weight: 600;
}
.cs-item__title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cs-badge {
  flex-shrink: 0;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 9px;
  font-size: 11px;
  line-height: 18px;
  text-align: center;
}
.cs-badge--issue {
  background: #d98c5f;
  color: #fff;
}
.cs-empty {
  padding: 16px;
  color: var(--r-text-faint, #8f8c84);
  font-size: 13px;
}
</style>
