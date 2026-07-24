<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import AiChat from "./AiChat.vue";
import type { ChatMessage } from "../composables/useReaderConversation";
import { useReaderPanelsStore } from "../../../stores/readerPanels";

defineProps<{ messages: ChatMessage[] }>();
const emit = defineEmits<{ (e: "ask", text: string): void }>();
const panels = useReaderPanelsStore();
const previewWidth = ref(panels.prefs.aiWidth);
let dragging = false;

function move(event: PointerEvent) {
  if (!dragging) return;
  previewWidth.value = Math.min(520, Math.max(280, window.innerWidth - event.clientX));
  document.documentElement.style.cursor = "col-resize";
}

function stop() {
  if (!dragging) return;
  dragging = false;
  panels.setAiWidth(previewWidth.value);
  document.documentElement.style.cursor = "";
  window.removeEventListener("pointermove", move);
  window.removeEventListener("pointerup", stop);
}

function start(event: PointerEvent) {
  event.preventDefault();
  dragging = true;
  previewWidth.value = panels.prefs.aiWidth;
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", stop, { once: true });
}

function resizeWithKeyboard(event: KeyboardEvent) {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  event.preventDefault();
  panels.setAiWidth(panels.prefs.aiWidth + (event.key === "ArrowLeft" ? 16 : -16));
}

onBeforeUnmount(stop);
</script>

<template>
  <aside class="ai-panel">
    <div
      class="panel-resizer"
      role="separator"
      aria-label="调整 AI 面板宽度"
      aria-orientation="vertical"
      :aria-valuenow="panels.prefs.aiWidth"
      aria-valuemin="280"
      aria-valuemax="520"
      tabindex="0"
      @pointerdown="start"
      @keydown="resizeWithKeyboard"
    />
    <AiChat
      class="panel-pane"
      :messages="messages"
      @ask="emit('ask', $event)"
      @close="panels.prefs.aiOpen = false"
    />
  </aside>
</template>

<style scoped>
.ai-panel { position: relative; min-width: 0; min-height: 0; overflow: hidden; border-left: 1px solid var(--r-border); background: var(--r-panel-bg); }
.panel-pane { height: 100%; }
.panel-resizer { position: absolute; z-index: 3; inset: 0 auto 0 -4px; width: 8px; cursor: col-resize; touch-action: none; }
.panel-resizer::after { content: ""; position: absolute; inset: 0 auto 0 3px; width: 1px; background: transparent; }
.panel-resizer:hover::after, .panel-resizer:focus-visible::after { background: var(--r-accent); }
</style>
