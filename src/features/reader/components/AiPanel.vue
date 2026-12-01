<script setup lang="ts">
// 阅读页左侧面板的布局壳：宽度 + 右缘拖拽条，内容由默认插槽提供（ReaderView 直接放 AiChat）。
import { toRef } from "vue";
import { useReaderPanelResize } from "../composables/useReaderPanelResize";
import { READER_PANEL_MAX_WIDTH, READER_PANEL_MIN_WIDTH } from "../model/readerPanelSizing";

const props = defineProps<{ width: number }>();
const emit = defineEmits<{
  (e: "update:width", value: number): void;
}>();
const width = toRef(props, "width");
const { start, resizeWithKeyboard } = useReaderPanelResize({
  width,
  setWidth: (value) => emit("update:width", value),
});
</script>

<template>
  <aside class="ai-panel">
    <div
      class="panel-resizer"
      role="separator"
      aria-label="调整 AI 面板宽度"
      aria-orientation="vertical"
      :aria-valuenow="width"
      :aria-valuemin="READER_PANEL_MIN_WIDTH"
      :aria-valuemax="READER_PANEL_MAX_WIDTH"
      tabindex="0"
      @pointerdown="start"
      @keydown="resizeWithKeyboard"
    />
    <div class="panel-pane">
      <slot />
    </div>
  </aside>
</template>

<style scoped>
.ai-panel {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  border-right: 1px solid var(--r-border);
  background: var(--r-panel-bg);
}
.panel-pane {
  height: 100%;
  display: grid;
  grid-template-rows: minmax(0, 1fr);
}
.panel-resizer {
  position: absolute;
  z-index: 3;
  inset: 0 -4px 0 auto;
  width: 8px;
  cursor: col-resize;
  touch-action: none;
}
.panel-resizer::after {
  content: "";
  position: absolute;
  inset: 0 auto 0 3px;
  width: 1px;
  background: transparent;
}
.panel-resizer:hover::after,
.panel-resizer:focus-visible::after {
  background: var(--r-accent);
}
</style>
