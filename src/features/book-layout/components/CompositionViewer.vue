<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import type { MeasuredContent } from "../dom/measureDocument";
import type { RenderContext } from "../dom/content";
import { renderContent } from "../dom/content";

const props = defineProps<{ content: MeasuredContent | null; context: RenderContext | null }>();
const emit = defineEmits<{ (event: "close"): void }>();
const dialog = ref<HTMLDialogElement | null>(null);
const host = ref<HTMLElement | null>(null);
watch(
  () => props.content,
  async (content) => {
    await nextTick();
    if (!content || !props.context || !host.value) return;
    host.value.style.width = `${content.width}px`;
    host.value.replaceChildren(renderContent(content.content, props.context));
    dialog.value?.showModal();
  },
);
</script>

<template>
  <dialog ref="dialog" class="composition-viewer" @close="emit('close')">
    <header>
      <span>原始字号 · 可横向滚动</span>
      <form method="dialog"><button>关闭</button></form>
    </header>
    <div class="composition-scroll"><div ref="host" /></div>
  </dialog>
</template>

<style scoped>
.composition-viewer {
  max-width: 90vw;
  max-height: 85vh;
  padding: 16px;
  color: var(--r-text);
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 8px;
}
header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 20px;
  margin-bottom: 16px;
  font: 13px/1.5 var(--font-ui);
}
button {
  color: inherit;
  background: transparent;
  border: 1px solid var(--r-border);
  border-radius: 4px;
  padding: 6px 12px;
  cursor: pointer;
}
.composition-scroll {
  max-width: 80vw;
  max-height: 65vh;
  overflow: auto;
}
</style>
