<script setup lang="ts">
import { keepFocus } from "../../../ui/keepFocus";
import { computed } from "vue";
import { ArrowLeft, Bot, MoreHorizontal, Search } from "@lucide/vue";
import { NButton, NDropdown, NSelect, NTooltip } from "naive-ui";
import type { DropdownOption } from "naive-ui";
import TypographySettings from "../../../components/reading/TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";

type MenuKey = "open-dictionary" | "open-glossary" | "toggle-word-mode" | "edit";

const props = defineProps<{
  bookTitle: string;
  showFocus: boolean;
  chapters: ChapterMeta[];
  currentChapterFile: string;
  progressPercent: number;
  aiOpen: boolean;
  sentenceMode?: boolean;
  modeSaving?: boolean;
  canEdit?: boolean;
}>();
const emit = defineEmits<{
  (e: "toggle-focus"): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "back" | "toggle-ai" | "search" | MenuKey): void;
}>();

const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title, value: chapter.file })),
);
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
  <header class="reader-topbar" @mousedown="keepFocus">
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
      <NTooltip placement="bottom">
        <template #trigger>
          <button
            type="button"
            class="focus-toggle"
            :aria-pressed="showFocus"
            @click="emit('toggle-focus')"
          >
            焦点
          </button>
        </template>
        {{
          showFocus
            ? "隐藏焦点高亮（↑↓ 仍可滑屏 · 改用鼠标点击看译文）"
            : "显示焦点高亮（↑↓ 切段 · ←→ 切句 · 空格 显隐译文）"
        }}
      </NTooltip>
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

.focus-toggle {
  margin-right: 4px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 4px 11px;
  color: var(--r-text-dim);
  background: transparent;
  font-size: 12px;
  cursor: pointer;
  transition:
    color var(--transition-base),
    border-color var(--transition-base),
    background var(--transition-base);
}

.focus-toggle:hover {
  color: var(--r-text);
  border-color: var(--r-text-faint);
}

.focus-toggle[aria-pressed="true"] {
  color: var(--r-accent);
  border-color: color-mix(in srgb, var(--r-accent) 40%, var(--r-border));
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
