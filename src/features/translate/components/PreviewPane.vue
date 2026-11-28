<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { X } from "@lucide/vue";
import type { Block, Sentence } from "../../../types/srpkg";
import BookFlow from "../../reader/components/BookFlow.vue";
import type { ViewMode } from "../../reader/types";
import { useReadingTypographyStore } from "../../../stores/readingTypography";

const props = defineProps<{
  blocks: Block[];
  assetUrl: (path: string) => string;
  focused: { blockId: string; sentenceId: string } | null;
}>();
const emit = defineEmits<{
  (e: "select", blockId: string, sentenceId: string): void;
  (e: "close"): void;
}>();

// The preview shows the book as the reader will: it follows the reading typography.
const typography = useReadingTypographyStore();
const layoutKey = computed(() => JSON.stringify(typography.cssVars));
const mode = ref<ViewMode>("bilingual");
const flow = ref<InstanceType<typeof BookFlow> | null>(null);
const modes: { value: ViewMode; label: string }[] = [
  { value: "original", label: "原文" },
  { value: "bilingual", label: "双语" },
  { value: "interlinear", label: "逐句" },
];

// Follow the sentence being edited.
watch(
  () => props.focused?.sentenceId,
  () => {
    if (props.focused) flow.value?.jumpTo({ ...props.focused, offset: 0 });
  },
);

function select(sentence: Sentence) {
  const block = props.blocks.find((item) => item.sentences.some((s) => s.id === sentence.id));
  if (block) emit("select", block.id, sentence.id);
}
</script>

<template>
  <section class="preview-pane" aria-label="阅读预览">
    <header class="preview-head">
      <strong>预览</strong>
      <div class="preview-modes" role="group" aria-label="预览模式">
        <button
          v-for="item in modes"
          :key="item.value"
          type="button"
          :aria-pressed="mode === item.value"
          @click="mode = item.value"
        >
          {{ item.label }}
        </button>
      </div>
      <button type="button" class="preview-close" aria-label="关闭预览" @click="emit('close')">
        <X :size="15" />
      </button>
    </header>
    <div class="preview-body" :style="typography.cssVars">
      <BookFlow
        ref="flow"
        :blocks="blocks"
        :bilingual="mode !== 'original'"
        :interlinear="mode === 'interlinear'"
        :paged="false"
        :layout-key="layoutKey"
        :asset-url="assetUrl"
        :focused-sentence-id="focused?.sentenceId"
        :initial-target="focused ? { ...focused, offset: 0 } : 'start'"
        @select-sentence="select"
        @ask-token="(_token, sentence) => select(sentence)"
      />
    </div>
  </section>
</template>

<style scoped>
.preview-pane {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-left: 1px solid var(--r-border);
  background: var(--r-bg);
}
.preview-head {
  height: 36px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 8px 0 16px;
  border-bottom: 1px solid var(--r-border);
  color: var(--r-text-faint);
  font: 600 11px var(--font-label);
  letter-spacing: 0.06em;
}
.preview-head strong {
  flex: 1;
  font-weight: inherit;
}
.preview-modes {
  display: flex;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 2px;
}
.preview-modes button,
.preview-close {
  border: 0;
  border-radius: 5px;
  padding: 2px 9px;
  color: var(--r-text-dim);
  background: transparent;
  font: 12px var(--font-ui);
  cursor: pointer;
}
.preview-modes button[aria-pressed="true"] {
  color: var(--r-accent);
  background: var(--r-panel-bg);
}
.preview-close {
  display: grid;
  place-items: center;
  padding: 4px;
}
.preview-close:hover {
  color: var(--r-text);
  background: var(--r-panel-bg);
}
.preview-body {
  flex: 1;
  min-height: 0;
}
</style>
