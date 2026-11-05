<script setup lang="ts">
import { computed } from "vue";
import { ArrowLeft, Bot, Download, History, Languages, Redo2, Save, Undo2 } from "@lucide/vue";
import { NButton, NDropdown, NSelect, NTooltip } from "naive-ui";
import TypographySettings from "../../../components/reading/TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";

const props = defineProps<{
  title: string;
  chapters: ChapterMeta[];
  currentChapterFile: string | null;
  dirty: boolean;
  saving: boolean;
  canUndo: boolean;
  canRedo: boolean;
  showGlossary: boolean;
  showAi: boolean;
  showHistory: boolean;
}>();
const emit = defineEmits<{
  (e: "back" | "save" | "undo" | "redo" | "export" | "read"): void;
  (e: "export-text", format: "txt" | "markdown", bilingual: boolean): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "update:showGlossary" | "update:showAi" | "update:showHistory", value: boolean): void;
}>();
const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title || chapter.id, value: chapter.file })),
);
const exportOptions = [
  { key: "srpkg", label: "srpkg · 保留完整排版" },
  { key: "txt-original", label: "TXT · 原文" },
  { key: "txt-bilingual", label: "TXT · 双语" },
  { key: "markdown-bilingual", label: "Markdown · 双语" },
];
function selectExport(key: string) {
  if (key === "srpkg") emit("export");
  else
    emit("export-text", key.startsWith("markdown") ? "markdown" : "txt", key.endsWith("bilingual"));
}
</script>

<template>
  <header class="project-topbar">
    <div class="pt-left">
      <NTooltip
        ><template #trigger
          ><NButton quaternary circle aria-label="返回书架" @click="emit('back')"
            ><template #icon><ArrowLeft :size="18" /></template></NButton></template
        >返回书架</NTooltip
      >
      <strong class="pt-title">{{ title }}</strong>
      <NSelect
        v-if="chapterOptions.length > 1"
        class="chapter-select"
        size="small"
        :options="chapterOptions"
        :value="currentChapterFile"
        @update:value="emit('update:currentChapterFile', $event)"
      />
    </div>
    <div class="pt-right">
      <span class="pt-status" :class="{ dirty }">{{
        saving ? "保存中" : dirty ? "未保存" : "已保存"
      }}</span>
      <NTooltip
        ><template #trigger
          ><NButton quaternary circle :disabled="!canUndo" aria-label="撤销" @click="emit('undo')"
            ><template #icon><Undo2 :size="16" /></template></NButton></template
        >撤销 (Ctrl+Z)</NTooltip
      >
      <NTooltip
        ><template #trigger
          ><NButton quaternary circle :disabled="!canRedo" aria-label="重做" @click="emit('redo')"
            ><template #icon><Redo2 :size="16" /></template></NButton></template
        >重做 (Ctrl+Shift+Z)</NTooltip
      >
      <NTooltip
        ><template #trigger
          ><NButton
            quaternary
            circle
            :loading="saving"
            :disabled="!dirty && !saving"
            aria-label="保存"
            @click="emit('save')"
            ><template #icon><Save :size="16" /></template></NButton></template
        >保存 (Ctrl+S)</NTooltip
      >
      <span class="toolbar-divider" />
      <NTooltip
        ><template #trigger
          ><NButton
            quaternary
            circle
            :type="showGlossary ? 'primary' : 'default'"
            aria-label="切换术语面板"
            @click="emit('update:showGlossary', !showGlossary)"
            ><template #icon><Languages :size="17" /></template></NButton></template
        >术语面板</NTooltip
      >
      <NTooltip
        ><template #trigger
          ><NButton
            quaternary
            circle
            :type="showAi ? 'primary' : 'default'"
            aria-label="切换 AI 面板"
            @click="emit('update:showAi', !showAi)"
            ><template #icon><Bot :size="17" /></template></NButton></template
        >AI 辅助</NTooltip
      >
      <NTooltip
        ><template #trigger
          ><NButton
            quaternary
            circle
            :type="showHistory ? 'primary' : 'default'"
            aria-label="切换历史面板"
            @click="emit('update:showHistory', !showHistory)"
            ><template #icon><History :size="17" /></template></NButton></template
        >查询历史</NTooltip
      >
      <TypographySettings />
      <NButton size="small" :disabled="saving" @click="emit('read')">阅读</NButton>
      <NDropdown :options="exportOptions" trigger="click" @select="selectExport"
        ><NButton size="small" type="primary" class="export-button"
          ><template #icon><Download :size="15" /></template><span>导出</span></NButton
        ></NDropdown
      >
    </div>
  </header>
</template>

<style scoped>
.project-topbar {
  height: 64px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  border-bottom: 1px solid var(--r-border);
  padding: 0 14px;
  background: var(--r-bar-bg);
}
.pt-left,
.pt-right {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
}
.pt-right {
  flex-shrink: 0;
}
.pt-title {
  max-width: 220px;
  overflow: hidden;
  color: var(--r-text-strong);
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chapter-select {
  width: 170px;
}
.pt-status {
  margin-right: 3px;
  color: var(--r-text-faint);
  font: 10px var(--font-label);
  white-space: nowrap;
}
.pt-status.dirty {
  color: var(--r-accent);
}
.toolbar-divider {
  width: 1px;
  height: 20px;
  margin: 0 2px;
  background: var(--r-border);
}
.export-button span {
  white-space: nowrap;
}
@media (max-width: 980px) {
  .pt-title {
    display: none;
  }
  .chapter-select {
    width: 145px;
  }
  .pt-status {
    display: none;
  }
  .export-button span {
    display: none;
  }
}
</style>
