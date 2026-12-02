<script setup lang="ts">
// AI 回答的富文本：parseRichText 解析出安全的 Markdown 子集节点，交给 RichBlocks 用模板渲染。
// 全程文本插值、不用 v-html，模型或书籍内容里的 HTML / 链接都只会显示为普通文字。
import { computed } from "vue";
import { linkCitations, parseRichText } from "../model/richText";
import RichBlocks from "./RichBlocks.vue";

/** refs：回答里能跳转的段落标签 n → 块 id（阅读页）。 */
const props = defineProps<{ text: string; refs?: Record<string, string> }>();
const emit = defineEmits<{ (e: "cite", blockId: string): void }>();
const blocks = computed(() => linkCitations(parseRichText(props.text), props.refs ?? {}));

function onClick(event: MouseEvent) {
  const cite = (event.target as HTMLElement).closest<HTMLElement>(".rich-cite");
  if (cite?.dataset.block) emit("cite", cite.dataset.block);
}
</script>

<template>
  <div class="rich-text" @click="onClick"><RichBlocks :blocks="blocks" /></div>
</template>

<style scoped>
/* 子组件是多根片段，不带本组件的 scope 属性，内部元素一律经 :deep 选中。 */
.rich-text {
  overflow-wrap: anywhere;
}

.rich-text :deep(p),
.rich-text :deep(ul),
.rich-text :deep(ol),
.rich-text :deep(pre),
.rich-text :deep(blockquote) {
  margin: 0 0 0.55em;
}

.rich-text :deep(.rich-cite) {
  padding: 0 0.2em;
  border: none;
  border-radius: 3px;
  background: color-mix(in srgb, var(--r-accent) 12%, transparent);
  color: var(--r-accent);
  font: inherit;
  font-size: 0.92em;
  cursor: pointer;
}

.rich-text :deep(.rich-cite:hover),
.rich-text :deep(.rich-cite:focus-visible) {
  background: color-mix(in srgb, var(--r-accent) 22%, transparent);
}

.rich-text :deep(:last-child) {
  margin-bottom: 0;
}

.rich-text :deep(.rich-heading) {
  margin: 0.2em 0 0.4em;
  font-weight: 700;
  line-height: 1.45;
}

.rich-text :deep(.rich-heading--1) {
  font-size: 1.08em;
}

.rich-text :deep(.rich-heading--2) {
  font-size: 1.04em;
}

.rich-text :deep(.rich-heading--3) {
  font-size: 1em;
}

.rich-text :deep(ul),
.rich-text :deep(ol) {
  padding-left: 1.3em;
}

.rich-text :deep(li) {
  margin: 0.15em 0;
}

.rich-text :deep(li > ul),
.rich-text :deep(li > ol) {
  margin: 0.15em 0 0;
}

.rich-text :deep(code) {
  border-radius: var(--radius-xs);
  padding: 0 4px;
  background: color-mix(in srgb, currentColor 10%, transparent);
  font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
  font-size: 0.92em;
}

.rich-text :deep(pre) {
  overflow-x: auto;
  border-radius: var(--radius-sm);
  padding: 8px 10px;
  background: color-mix(in srgb, currentColor 7%, transparent);
  white-space: pre;
}

.rich-text :deep(pre code) {
  padding: 0;
  background: none;
}

.rich-text :deep(blockquote) {
  border-left: 3px solid var(--r-accent);
  padding-left: 10px;
  color: var(--r-text-dim);
}

.rich-text :deep(hr) {
  margin: 0.6em 0;
  border: 0;
  border-top: 1px solid var(--r-border);
}
</style>
