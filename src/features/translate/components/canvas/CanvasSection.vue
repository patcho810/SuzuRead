<script setup lang="ts">
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Block } from "../../../../types/srpkg";
import type { NumberedNote } from "../../../book-layout/model/annotations";
import { blankSourceLines } from "../../../book-layout/model/spacing";
import type { SourceTarget } from "../../model/sourceMenu";
import SentenceRow from "./SentenceRow.vue";
import { canvasKey } from "./canvasContext";

const props = defineProps<{
  index: number;
  blocks: Block[];
  /** Index of `blocks[0]` within the chapter. */
  firstBlock: number;
  sentenceCount: number;
  /** The selected sentence, only when it lies in this section (keeps other sections inert). */
  activeId: string | null;
  notesByBlock: Map<string, NumberedNote[]>;
}>();
const emit = defineEmits<{
  (e: "select", blockId: string, sentenceId: string): void;
  (e: "save", blockId: string, sentenceId: string, text: string): void;
  (e: "move", sentenceId: string, direction: 1 | -1, caret: "start" | "end"): void;
  (e: "menu", target: SourceTarget, x: number, y: number): void;
  (e: "note", blockId: string, noteId: string): void;
}>();

const ctx = inject(canvasKey)!;
const el = ref<HTMLElement | null>(null);
const intersecting = ref(false);
const measured = ref<number | null>(null);
const visible = computed(() => intersecting.value || ctx.forcedSection.value === props.index);
const placeholder = computed(
  () => measured.value ?? Math.max(1, props.sentenceCount) * ctx.rowHeight.value,
);

let intersection: IntersectionObserver | null = null;
let resize: ResizeObserver | null = null;
onMounted(() => {
  intersection = new IntersectionObserver(
    ([entry]) => (intersecting.value = entry.isIntersecting),
    { root: ctx.root.value, rootMargin: "120% 0px" },
  );
  resize = new ResizeObserver(() => {
    if (!visible.value || !el.value) return;
    measured.value = el.value.offsetHeight;
    // Teach the estimate for sections not rendered yet.
    const perRow = measured.value / Math.max(1, props.sentenceCount);
    ctx.rowHeight.value = Math.round(ctx.rowHeight.value * 0.8 + perRow * 0.2);
  });
  intersection.observe(el.value!);
  resize.observe(el.value!);
});
onBeforeUnmount(() => {
  intersection?.disconnect();
  resize?.disconnect();
});
// Structural edits change the content; the old measurement no longer applies.
watch(
  () => props.blocks,
  () => (measured.value = null),
);

function hints(block: Block, offset: number): string[] {
  const result: string[] = [];
  const layout = block.layout;
  if (layout?.page_break_before && layout.page_break_after) result.push("单独成页");
  else if (layout?.page_break_before) result.push("前面分页");
  const blank = block.source_spacing
    ? blankSourceLines(block.source_spacing.before, props.firstBlock + offset === 0)
    : block.gap_before;
  if (blank) result.push(`空 ${blank} 行`);
  return result;
}
</script>

<template>
  <div
    ref="el"
    class="canvas-section"
    :style="visible ? undefined : { height: `${placeholder}px` }"
  >
    <template v-if="visible">
      <section
        v-for="(block, offset) in blocks"
        :key="block.id"
        class="tc-block"
        :class="[
          `tc-block--${block.type}`,
          { 'tc-block--after-page': block.layout?.page_break_after },
        ]"
        :data-block-id="block.id"
      >
        <div v-if="hints(block, offset).length" class="tc-hints">
          <span v-for="hint in hints(block, offset)" :key="hint">{{ hint }}</span>
        </div>
        <div v-if="block.type === 'image'" class="tc-image">
          {{ block.image?.alt || block.image?.caption || "插图" }}
        </div>
        <div
          v-else-if="block.type === 'separator'"
          class="tc-separator"
          title="右键可删除分隔线"
          @contextmenu.prevent="
            emit(
              'menu',
              { blockId: block.id, sentenceId: '', offset: null, ranges: [] },
              $event.clientX,
              $event.clientY,
            )
          "
        >
          <span>分隔线</span>
        </div>
        <SentenceRow
          v-for="(sentence, sentenceIndex) in block.sentences"
          v-else
          :key="sentence.id"
          :block="block"
          :sentence="sentence"
          :sentence-index="sentenceIndex"
          :active="activeId === sentence.id"
          :notes="notesByBlock.get(block.id) ?? []"
          @select="emit('select', block.id, sentence.id)"
          @save="(text) => emit('save', block.id, sentence.id, text)"
          @move="(direction, caret) => emit('move', sentence.id, direction, caret)"
          @menu="(target, x, y) => emit('menu', target, x, y)"
          @note="(noteId) => emit('note', block.id, noteId)"
        />
      </section>
    </template>
  </div>
</template>

<style scoped>
.tc-block {
  border-bottom: 1px solid var(--r-border);
}
.tc-block--after-page {
  border-bottom: 1px dashed var(--r-text-faint);
}
.tc-block--heading :deep(.source-cell) {
  font-size: calc(var(--editor-font-size, 17px) * 1.18);
  font-weight: 650;
}
/* The translated heading reads as a heading too, and sits level with its source. */
.tc-block--heading :deep(.target-cell textarea) {
  font-size: calc(var(--editor-font-size, 17px) * 1.04);
  font-weight: 650;
  line-height: 2.04;
}
.tc-hints {
  display: flex;
  gap: 8px;
  padding: 8px 24px 0;
}
.tc-hints span {
  border-radius: var(--radius-xs);
  padding: 1px 6px;
  color: var(--r-text-faint);
  background: var(--r-panel-bg);
  font: 11px var(--font-ui);
}
.tc-image {
  padding: 28px 24px;
  color: var(--r-text-faint);
  background: var(--r-panel-bg);
  font-size: 13px;
  text-align: center;
}
.tc-separator {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 24px;
  color: var(--r-text-faint);
  font-size: 12px;
}
.tc-separator::before,
.tc-separator::after {
  content: "";
  flex: 1;
  border-top: 1px solid var(--r-border);
}
</style>
