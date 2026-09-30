<script setup lang="ts">
import { computed } from "vue";
import { ArrowDownToLine, ArrowLeft, ArrowUpToLine, BookOpen, Bot } from "@lucide/vue";
import { NButton, NSelect, NTooltip } from "naive-ui";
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
  sentenceMode?: boolean;
  modeSaving?: boolean;
  canEdit?: boolean;
}>();
const emit = defineEmits<{
  (e: "update:viewMode", value: ViewMode): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "jump-top"): void;
  (e: "jump-bottom"): void;
  (e: "back"): void;
  (e: "toggle-ai"): void;
  (e: "open-glossary"): void;
  (e: "open-dictionary" | "toggle-word-mode" | "edit"): void;
}>();
const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title, value: chapter.file })),
);
</script>

<template>
  <header class="reader-topbar">
    <div class="reader-title">
      <NTooltip trigger="hover">
        <template #trigger>
          <NButton quaternary circle aria-label="返回书架" class="back-btn" @click="emit('back')">
            <template #icon><ArrowLeft :size="17" /></template>
          </NButton>
        </template>
        返回书架
      </NTooltip>
      <strong :title="bookTitle">{{ bookTitle }}</strong>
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
      <div class="progress-pill" :title="`本章阅读进度：${progressPercent}%`">
        <div class="progress-pill__bar">
          <i :style="{ width: `${progressPercent}%` }" />
        </div>
        <span class="progress-pill__text">{{ progressPercent }}%</span>
      </div>

      <div class="jump-actions">
        <NTooltip>
          <template #trigger>
            <NButton quaternary size="small" aria-label="回到章首" @click="emit('jump-top')">
              <template #icon><ArrowUpToLine :size="15" /></template>
            </NButton>
          </template>
          回到章首
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton quaternary size="small" aria-label="跳到章尾" @click="emit('jump-bottom')">
              <template #icon><ArrowDownToLine :size="15" /></template>
            </NButton>
          </template>
          跳到章尾
        </NTooltip>
      </div>

      <div class="mode-switch-segmented" role="group" aria-label="阅读视图模式">
        <button
          type="button"
          :class="{ active: viewMode === 'original' }"
          @click="emit('update:viewMode', 'original')"
        >
          原文
        </button>
        <button
          type="button"
          :class="{ active: viewMode === 'ruby' }"
          @click="emit('update:viewMode', 'ruby')"
        >
          注音
        </button>
        <button
          type="button"
          :class="{ active: viewMode === 'bilingual' }"
          @click="emit('update:viewMode', 'bilingual')"
        >
          双语
        </button>
      </div>

      <NTooltip>
        <template #trigger>
          <NButton
            quaternary
            circle
            size="small"
            :type="aiOpen ? 'primary' : 'default'"
            class="ai-toggle-btn"
            :class="{ 'ai-toggle-btn--active': aiOpen }"
            aria-label="切换 AI 句子分析"
            @click="emit('toggle-ai')"
          >
            <template #icon><Bot :size="16" /></template>
          </NButton>
        </template>
        AI 伴读与分析
      </NTooltip>

      <TypographySettings />
      <NButton size="small" quaternary @click="emit('open-dictionary')">查词</NButton>
      <NButton
        size="small"
        quaternary
        :loading="modeSaving"
        :aria-pressed="sentenceMode"
        @click="emit('toggle-word-mode')"
        >{{ sentenceMode ? "句级" : "词级" }}</NButton
      >
      <NButton size="small" :disabled="!canEdit" @click="emit('edit')">精译</NButton>
      <NTooltip>
        <template #trigger
          ><NButton
            quaternary
            circle
            size="small"
            aria-label="本书词表"
            @click="emit('open-glossary')"
            ><template #icon><BookOpen :size="16" /></template></NButton
        ></template>
        本书词表
      </NTooltip>
    </div>
  </header>
</template>

<style scoped>
.reader-topbar {
  height: 56px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  border-bottom: 1px solid var(--r-border);
  padding: 0 16px;
  background: var(--r-bar-bg);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  user-select: none;
  z-index: 20;
}

.reader-title,
.reader-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.back-btn {
  color: var(--r-text-dim);
  transition: all var(--transition-base);
}

.back-btn:hover {
  color: var(--r-text);
}

.reader-title > strong {
  max-width: 260px;
  overflow: hidden;
  color: var(--r-text-strong);
  font-size: 14.5px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chapter-select {
  width: 170px;
}

.reader-actions {
  flex-shrink: 0;
  gap: 12px;
}

.progress-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: var(--radius-full);
  padding: 3px 10px 3px 8px;
}

.progress-pill__bar {
  width: 50px;
  height: 4px;
  border-radius: 4px;
  background: var(--r-border);
  overflow: hidden;
}

.progress-pill__bar i {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--r-accent);
  transition: width 200ms ease;
}

.progress-pill__text {
  font: 11px var(--font-label);
  font-weight: 600;
  color: var(--r-text-dim);
  font-variant-numeric: tabular-nums;
}

.jump-actions {
  display: flex;
  align-items: center;
  gap: 2px;
}

/* Segmented Mode Switch */
.mode-switch-segmented {
  display: flex;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 2px;
}

.mode-switch-segmented button {
  border: 0;
  background: transparent;
  color: var(--r-text-dim);
  font-size: 12px;
  font-weight: 550;
  padding: 4px 10px;
  border-radius: 6px;
  cursor: pointer;
  transition: all var(--transition-base);
}

.mode-switch-segmented button:hover {
  color: var(--r-text);
}

.mode-switch-segmented button.active {
  color: var(--r-accent);
  background: var(--r-bg);
  box-shadow: var(--shadow-sm);
}

.ai-toggle-btn--active {
  background: var(--r-chip-bg) !important;
  color: var(--r-accent) !important;
}

@media (max-width: 1050px) {
  .progress-pill {
    display: none;
  }
  .reader-title > strong {
    max-width: 160px;
  }
}

@media (max-width: 820px) {
  .chapter-select {
    width: 130px;
  }
  .jump-actions {
    display: none;
  }
}
</style>
