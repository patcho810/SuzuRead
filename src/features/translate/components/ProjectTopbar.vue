<script setup lang="ts">
import { computed } from "vue";
import { ArrowLeft, Columns2, MoreHorizontal, PanelRight, Sparkles } from "@lucide/vue";
import { NButton, NDropdown, NPopover, NSelect, NSlider, NTooltip } from "naive-ui";
import type { DropdownOption } from "naive-ui";
import { EDITOR_FONT_RANGE, useEditorPrefsStore } from "../../../stores/editorPrefs";
import type { ChapterMeta } from "../../../types/srpkg";

export type AiMenuKey = "draft" | "structure";
export type ProjectMenuKey =
  | "undo"
  | "redo"
  | "read"
  | "export-srpkg"
  | "export-txt"
  | "export-txt-bilingual"
  | "export-md-bilingual";

const props = defineProps<{
  title: string;
  chapters: ChapterMeta[];
  currentChapterFile: string | null;
  dirty: boolean;
  saving: boolean;
  canUndo: boolean;
  canRedo: boolean;
  showSide: boolean;
  showPreview: boolean;
}>();
const emit = defineEmits<{
  (e: "back" | "toggle-side" | "toggle-preview"): void;
  (e: "select-chapter", file: string): void;
  (e: "menu", key: ProjectMenuKey): void;
  (e: "ai", key: AiMenuKey): void;
}>();

const editorPrefs = useEditorPrefsStore();
const chapterOptions = computed(() =>
  props.chapters.map((chapter) => ({ label: chapter.title || chapter.id, value: chapter.file })),
);
const menuOptions = computed<DropdownOption[]>(() => [
  { key: "undo", label: "撤销　Ctrl+Z", disabled: !props.canUndo },
  { key: "redo", label: "重做　Ctrl+Shift+Z", disabled: !props.canRedo },
  { type: "divider", key: "d1" },
  { key: "read", label: "在阅读中打开", disabled: props.saving },
  { type: "divider", key: "d2" },
  {
    key: "export",
    label: "导出",
    children: [
      { key: "export-srpkg", label: "srpkg 阅读包" },
      { key: "export-txt", label: "TXT · 原文" },
      { key: "export-txt-bilingual", label: "TXT · 双语" },
      { key: "export-md-bilingual", label: "Markdown · 双语" },
    ],
  },
]);
const aiOptions: DropdownOption[] = [
  { key: "draft", label: "生成译文基稿…" },
  { key: "structure", label: "整理结构…" },
];
const status = computed(() => (props.saving ? "保存中…" : props.dirty ? "未保存" : "已保存"));
</script>

<template>
  <header class="project-topbar">
    <NTooltip placement="bottom">
      <template #trigger>
        <NButton quaternary circle aria-label="返回书架" @click="emit('back')">
          <template #icon><ArrowLeft :size="18" /></template>
        </NButton>
      </template>
      返回书架
    </NTooltip>
    <strong class="pt-title" :title="title">{{ title }}</strong>
    <NSelect
      v-if="chapterOptions.length > 1"
      class="pt-chapter"
      size="small"
      :options="chapterOptions"
      :value="currentChapterFile"
      @update:value="emit('select-chapter', $event)"
    />
    <span class="pt-spacer" />
    <span class="pt-status" :class="{ 'pt-status--dirty': dirty && !saving }">{{ status }}</span>
    <NDropdown
      trigger="click"
      placement="bottom-end"
      :options="aiOptions"
      @select="(key: AiMenuKey) => emit('ai', key)"
    >
      <NButton quaternary size="small" aria-label="AI 工具">
        <template #icon><Sparkles :size="15" /></template>
        AI
      </NButton>
    </NDropdown>
    <NTooltip placement="bottom">
      <template #trigger>
        <NButton
          quaternary
          circle
          aria-label="阅读预览"
          :type="showPreview ? 'primary' : 'default'"
          @click="emit('toggle-preview')"
        >
          <template #icon><Columns2 :size="17" /></template>
        </NButton>
      </template>
      阅读预览
    </NTooltip>
    <NTooltip placement="bottom">
      <template #trigger>
        <NButton
          quaternary
          circle
          aria-label="术语与 AI"
          :type="showSide ? 'primary' : 'default'"
          @click="emit('toggle-side')"
        >
          <template #icon><PanelRight :size="17" /></template>
        </NButton>
      </template>
      术语与 AI
    </NTooltip>
    <NPopover trigger="click" placement="bottom-end" :width="220">
      <template #trigger>
        <NButton quaternary circle aria-label="编辑区字号" title="编辑区字号">Aa</NButton>
      </template>
      <div class="pt-font">
        <span>编辑区字号</span>
        <span>{{ editorPrefs.fontSize }}px</span>
      </div>
      <NSlider
        v-model:value="editorPrefs.fontSize"
        :min="EDITOR_FONT_RANGE.min"
        :max="EDITOR_FONT_RANGE.max"
        :step="EDITOR_FONT_RANGE.step"
        :tooltip="false"
      />
    </NPopover>
    <NDropdown
      trigger="click"
      placement="bottom-end"
      :options="menuOptions"
      @select="(key: ProjectMenuKey) => emit('menu', key)"
    >
      <NButton quaternary circle aria-label="更多">
        <template #icon><MoreHorizontal :size="18" /></template>
      </NButton>
    </NDropdown>
  </header>
</template>

<style scoped>
.project-topbar {
  height: 52px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  border-bottom: 1px solid var(--r-border);
  background: var(--r-bar-bg);
}
.pt-title {
  max-width: 280px;
  overflow: hidden;
  color: var(--r-text-strong);
  font-size: 14px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pt-chapter {
  width: 180px;
}
.pt-font {
  display: flex;
  justify-content: space-between;
  margin-bottom: 6px;
  font-size: 13px;
}
.pt-spacer {
  flex: 1;
}
.pt-status {
  margin-right: 4px;
  color: var(--r-text-faint);
  font-size: 12px;
}
.pt-status--dirty {
  color: var(--r-accent);
}
@media (max-width: 860px) {
  .pt-title {
    max-width: 140px;
  }
  .pt-chapter {
    width: 130px;
  }
}
</style>
