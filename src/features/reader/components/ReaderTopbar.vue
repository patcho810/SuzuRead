<script setup lang="ts">
// 阅读页顶栏：大返回键 + 书名 + 章节选择器（多章时）+ 三视图切换（原文/注音/双语）。
import { computed } from "vue";
import { NButton, NButtonGroup, NSelect, NTooltip } from "naive-ui";
import { useRouter } from "vue-router";
import TypographySettings from "./TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";
import type { ViewMode } from "../types";

const props = defineProps<{
  bookTitle: string;
  viewMode: ViewMode;
  /** 章节目录（来自 manifest.chapters）。 */
  chapters: ChapterMeta[];
  /** 当前章节文件（manifest.chapters[].file），与选择器双向绑定。 */
  currentChapterFile: string;
  /** 本章滚动进度百分比（0–100 整数）。 */
  progressPercent: number;
}>();

const emit = defineEmits<{
  (e: "update:viewMode", value: ViewMode): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "jump-top"): void;
  (e: "jump-bottom"): void;
}>();

const router = useRouter();

// 选择器选项：value=章节文件（切章的键），label=标题。单章时不展示选择器。
const chapterOptions = computed(() =>
  props.chapters.map((ch) => ({ label: ch.title, value: ch.file })),
);
</script>

<template>
  <header class="reader-topbar">
    <div class="reader-title">
      <NTooltip trigger="hover">
        <template #trigger>
          <NButton quaternary class="back-button" @click="router.push({ name: 'library' })">
            ←
          </NButton>
        </template>
        返回书架
      </NTooltip>
      <strong class="reader-title__book">{{ bookTitle }}</strong>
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
      <span class="reader-progress" :title="`本章进度 ${progressPercent}%`">{{ progressPercent }}%</span>
      <NButtonGroup>
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton @click="emit('jump-top')">⤒</NButton>
          </template>
          回到章首
        </NTooltip>
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton @click="emit('jump-bottom')">⤓</NButton>
          </template>
          跳到章尾
        </NTooltip>
      </NButtonGroup>
      <NButtonGroup>
        <NButton
          :type="viewMode === 'original' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'original')"
        >
          原文
        </NButton>
        <NButton
          :type="viewMode === 'ruby' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'ruby')"
        >
          注音
        </NButton>
        <NButton
          :type="viewMode === 'bilingual' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'bilingual')"
        >
          双语
        </NButton>
      </NButtonGroup>
      <TypographySettings />
    </div>
  </header>
</template>

<style scoped>
.reader-topbar {
  height: 78px;
  border-bottom: 1px solid var(--r-border, #30332f);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 0 20px;
  background: var(--r-bar-bg, #171918);
}

.reader-title,
.reader-actions {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.back-button {
  width: 44px;
  height: 44px;
  color: var(--r-text-strong, #f1efe7);
  font-size: 24px;
  line-height: 1;
}

.chapter-select {
  width: 200px;
  flex: none;
}

.reader-title__book {
  max-width: 420px;
  overflow: hidden;
  font-size: 18px;
  line-height: 1.25;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.icon-button {
  color: var(--r-text-strong, #f1efe7);
}

/* 本章进度读数：等宽数字避免百分比跳动时抖动。 */
.reader-progress {
  color: var(--r-text-faint, #9f9d96);
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

@media (max-width: 680px) {
  .reader-topbar {
    height: auto;
    min-height: 78px;
    align-items: stretch;
    flex-direction: column;
    padding: 12px;
  }

  .reader-title,
  .reader-actions {
    width: 100%;
    justify-content: space-between;
  }
}
</style>
