<script setup lang="ts">
import { toRef } from "vue";
import AiChat from "../../assistant/components/AiChat.vue";
import type { ChatMessage } from "../../assistant/composables/useAssistantConversation";
import { useReaderPanelResize } from "../composables/useReaderPanelResize";
import { READER_PANEL_MAX_WIDTH, READER_PANEL_MIN_WIDTH } from "../model/readerPanelSizing";

const props = defineProps<{ messages: ChatMessage[]; width: number }>();
const emit = defineEmits<{
  (e: "ask", text: string): void;
  (e: "close"): void;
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
    <AiChat
      class="panel-pane"
      :messages="messages"
      @ask="emit('ask', $event)"
      @close="emit('close')"
    />
  </aside>
</template>

<style scoped>
.ai-panel {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  border-left: 1px solid var(--r-border);
  background: var(--r-panel-bg);
}
.panel-pane {
  height: 100%;
}
.panel-resizer {
  position: absolute;
  z-index: 3;
  inset: 0 auto 0 -4px;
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
