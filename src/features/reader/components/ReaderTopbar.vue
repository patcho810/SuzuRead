<script setup lang="ts">
import { computed } from "vue";
import { ArrowLeft, Bot, MoreHorizontal, Search } from "@lucide/vue";
import { NButton, NDropdown, NSelect, NTooltip } from "naive-ui";
import type { DropdownOption } from "naive-ui";
import TypographySettings from "../../../components/reading/TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";
import type { ViewMode } from "../types";

type MenuKey = "open-dictionary" | "open-glossary" | "toggle-word-mode" | "edit";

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
  (e: "back" | "toggle-ai" | "search" | MenuKey): void;
}>();

const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title, value: chapter.file })),
);
const modes: { value: ViewMode; label: string; title: string }[] = [
  { value: "original", label: "原文", title: "只看原文" },
  { value: "bilingual", label: "双语", title: "段落对照" },
  { value: "interlinear", label: "逐句", title: "逐句对照" },
];
// Less frequent actions live in one menu instead of a row of buttons.
const menuOptions = computed<DropdownOption[]>(() => [
  { key: "open-dictionary", label: "查词典" },
  { key: "open-glossary", label: "术语表" },
  { type: "divider", key: "d1" },
  {
    key: "toggle-word-mode",
    label: props.sentenceMode ? "开启点词查询" : "关闭点词查询",
    disabled: props.modeSaving,
  },
  { key: "edit", label: "编辑译文", disabled: !props.canEdit },
]);
</script>

<template>
  <header class="reader-topbar">
    <div class="reader-title">
      <NTooltip placement="bottom">
        <template #trigger>
          <NButton quaternary circle aria-label="返回书架" @click="emit('back')">
            <template #icon><ArrowLeft :size="18" /></template>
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
      <span class="reader-progress" :title="`本章阅读进度 ${progressPercent}%`">
        {{ progressPercent }}%
      </span>
      <div class="mode-switch" role="group" aria-label="阅读模式">
        <button
          v-for="mode in modes"
          :key="mode.value"
          type="button"
          :title="mode.title"
          :aria-pressed="viewMode === mode.value"
          @click="emit('update:viewMode', mode.value)"
        >
          {{ mode.label }}
        </button>
      </div>
      <NTooltip placement="bottom">
        <template #trigger>
          <NButton quaternary circle aria-label="书内搜索" @click="emit('search')">
            <template #icon><Search :size="17" /></template>
          </NButton>
        </template>
        书内搜索
      </NTooltip>
      <NTooltip placement="bottom">
        <template #trigger>
          <NButton
            quaternary
            circle
            :type="aiOpen ? 'primary' : 'default'"
            aria-label="AI 伴读"
            @click="emit('toggle-ai')"
          >
            <template #icon><Bot :size="17" /></template>
          </NButton>
        </template>
        AI 伴读
      </NTooltip>
      <TypographySettings />
      <NDropdown
        trigger="click"
        placement="bottom-end"
        :options="menuOptions"
        @select="(key: MenuKey) => emit(key)"
      >
        <NButton quaternary circle aria-label="更多">
          <template #icon><MoreHorizontal :size="18" /></template>
        </NButton>
      </NDropdown>
    </div>
  </header>
</template>

<style scoped>
.reader-topbar {
  height: 52px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  border-bottom: 1px solid var(--r-border);
  padding: 0 12px;
  background: var(--r-bar-bg);
  user-select: none;
}

.reader-title,
.reader-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.reader-actions {
  flex-shrink: 0;
}

.reader-title > strong {
  max-width: 280px;
  overflow: hidden;
  color: var(--r-text-strong);
  font-size: 14px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chapter-select {
  width: 180px;
}

.reader-progress {
  margin-right: 4px;
  color: var(--r-text-faint);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.mode-switch {
  display: flex;
  margin-right: 4px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 2px;
}

.mode-switch button {
  border: 0;
  border-radius: 5px;
  padding: 3px 10px;
  color: var(--r-text-dim);
  background: transparent;
  font-size: 12px;
  cursor: pointer;
  transition:
    color var(--transition-base),
    background var(--transition-base);
}

.mode-switch button:hover {
  color: var(--r-text);
}

.mode-switch button[aria-pressed="true"] {
  color: var(--r-accent);
  background: var(--r-panel-bg);
}

@media (max-width: 860px) {
  .reader-progress {
    display: none;
  }
  .reader-title > strong {
    max-width: 140px;
  }
  .chapter-select {
    width: 130px;
  }
}
</style>
