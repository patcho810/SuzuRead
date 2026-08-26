<script setup lang="ts">
import { computed } from "vue";
import { ArrowDownToLine, ArrowLeft, ArrowUpToLine, Bot } from "@lucide/vue";
import { NButton, NButtonGroup, NSelect, NTooltip } from "naive-ui";
import TypographySettings from "../../../components/reading/TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";
import type { ViewMode } from "../types";

const props = defineProps<{
  bookTitle: string;
  viewMode: ViewMode;
  chapters: ChapterMeta[];
  currentChapterFile: string;
  progressPercent: number;
  aiOpen: boolean;
}>();
const emit = defineEmits<{
  (e: "update:viewMode", value: ViewMode): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "jump-top"): void;
  (e: "jump-bottom"): void;
  (e: "back"): void;
  (e: "toggle-ai"): void;
}>();
const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title, value: chapter.file })),
);
</script>

<template>
  <header class="reader-topbar">
    <div class="reader-title">
      <NTooltip trigger="hover">
        <template #trigger
          ><NButton quaternary circle aria-label="返回书架" @click="emit('back')"
            ><template #icon><ArrowLeft :size="18" /></template></NButton
        ></template>
        返回书架
      </NTooltip>
      <strong>{{ bookTitle }}</strong>
      <NSelect
        v-if="chapterOptions.length > 1"
        class="chapter-select"
        size="small"
        :options="chapterOptions"
        :value="currentChapterFile"
        @update:value="emit('update:currentChapterFile', $event)"
      />
    </div>

    <div class="reader-actions">
      <div class="progress-block" :title="`本章进度 ${progressPercent}%`">
        <span>阅读进度</span><strong>{{ progressPercent }}%</strong>
        <div><i :style="{ width: `${progressPercent}%` }" /></div>
      </div>
      <NButtonGroup size="small">
        <NTooltip
          ><template #trigger
            ><NButton quaternary aria-label="回到章首" @click="emit('jump-top')"
              ><template #icon><ArrowUpToLine :size="16" /></template></NButton></template
          >回到章首</NTooltip
        >
        <NTooltip
          ><template #trigger
            ><NButton quaternary aria-label="跳到章尾" @click="emit('jump-bottom')"
              ><template #icon><ArrowDownToLine :size="16" /></template></NButton></template
          >跳到章尾</NTooltip
        >
      </NButtonGroup>
      <NButtonGroup size="small" class="mode-switch">
        <NButton
          :type="viewMode === 'original' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'original')"
          >原文</NButton
        >
        <NButton
          :type="viewMode === 'ruby' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'ruby')"
          >注音</NButton
        >
        <NButton
          :type="viewMode === 'bilingual' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'bilingual')"
          >双语</NButton
        >
      </NButtonGroup>
      <NTooltip
        ><template #trigger
          ><NButton
            quaternary
            circle
            :type="aiOpen ? 'primary' : 'default'"
            aria-label="切换 AI 句子分析"
            @click="emit('toggle-ai')"
            ><template #icon><Bot :size="17" /></template></NButton></template
        >AI 句子分析</NTooltip
      >
      <TypographySettings />
    </div>
  </header>
</template>

<style scoped>
.reader-topbar {
  height: 64px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  border-bottom: 1px solid var(--r-border);
  padding: 0 14px;
  background: var(--r-bar-bg);
}
.reader-title,
.reader-actions {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}
.reader-title > strong {
  max-width: 280px;
  overflow: hidden;
  color: var(--r-text-strong);
  font-size: 15px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chapter-select {
  width: 176px;
}
.reader-actions {
  flex-shrink: 0;
}
.progress-block {
  width: 130px;
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 4px 8px;
  color: var(--r-text-faint);
  font: 9px var(--font-label);
}
.progress-block strong {
  color: var(--r-text);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.progress-block div {
  grid-column: 1 / -1;
  height: 3px;
  overflow: hidden;
  border-radius: 3px;
  background: var(--r-border);
}
.progress-block i {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--r-accent);
  transition: width 160ms ease;
}
@media (max-width: 1050px) {
  .progress-block {
    display: none;
  }
  .reader-title > strong {
    max-width: 180px;
  }
}
@media (max-width: 820px) {
  .chapter-select {
    width: 145px;
  }
  .mode-switch :deep(.n-button) {
    padding: 0 8px;
  }
}
</style>
