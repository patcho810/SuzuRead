<script setup lang="ts">
import { inject, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Block, Sentence } from "../../../../types/srpkg";
import type { TextRange } from "../../../../types/layout";
import type { NumberedNote } from "../../../book-layout/model/annotations";
import { leafStart, selectedSourceRanges, sourceLeaf } from "../../../book-layout/dom/selection";
import AuthoredSentence from "../../../book-layout/components/AuthoredSentence.vue";
import type { SourceTarget } from "../../model/sourceMenu";
import { canvasKey } from "./canvasContext";

const props = defineProps<{
  block: Block;
  sentence: Sentence;
  sentenceIndex: number;
  active: boolean;
  notes: NumberedNote[];
}>();
const emit = defineEmits<{
  (e: "select"): void;
  (e: "save", text: string): void;
  (e: "move", direction: 1 | -1, caret: "start" | "end"): void;
  (e: "menu", target: SourceTarget, x: number, y: number): void;
  (e: "note", noteId: string): void;
}>();

const ctx = inject(canvasKey)!;
const row = ref<HTMLElement | null>(null);
const input = ref<HTMLTextAreaElement | null>(null);
// The row owns its draft, so typing re-renders only this row.
const draft = ref(props.sentence.translation?.text ?? "");
watch(
  () => props.sentence.translation?.text ?? "",
  (text) => (draft.value = text),
);

function commit() {
  if (draft.value !== (props.sentence.translation?.text ?? "")) emit("save", draft.value);
}

const api = {
  commit,
  focus(caret: "start" | "end") {
    const box = input.value;
    if (!box) return;
    box.focus({ preventScroll: true });
    const position = caret === "start" ? 0 : box.value.length;
    box.setSelectionRange(position, position);
    row.value?.scrollIntoView({ block: "nearest" });
  },
  element: () => row.value,
};
onMounted(() => ctx.rows.set(props.sentence.id, api));
onBeforeUnmount(() => {
  // A row scrolled out of view must not lose what was typed into it.
  commit();
  if (ctx.rows.get(props.sentence.id) === api) ctx.rows.delete(props.sentence.id);
});

/** A box that does not wrap: moving the caret up or down cannot stay inside it. */
function singleLine(box: HTMLTextAreaElement) {
  const line = Number.parseFloat(getComputedStyle(box).lineHeight) || 24;
  return !box.value.includes("\n") && box.scrollHeight <= line * 1.6 + 12;
}

function onKeydown(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229) return; // IME is confirming a candidate.
  const box = event.target as HTMLTextAreaElement;
  const caret = box.selectionStart;
  const collapsed = caret === box.selectionEnd;
  if (event.key === "Enter" && !event.shiftKey && !event.altKey) {
    event.preventDefault();
    commit();
    emit("move", 1, "end");
  } else if (event.key === "ArrowUp" && collapsed && !event.shiftKey) {
    if (caret === 0 || (singleLine(box) && !box.value.slice(0, caret).includes("\n"))) {
      event.preventDefault();
      emit("move", -1, "end");
    }
  } else if (event.key === "ArrowDown" && collapsed && !event.shiftKey) {
    if (caret === box.value.length || (singleLine(box) && !box.value.slice(caret).includes("\n"))) {
      event.preventDefault();
      emit("move", 1, "start");
    }
  }
}

/** UTF-16 offset of a screen point inside this sentence's text, if it lands on it. */
function caretOffset(x: number, y: number): number | null {
  const doc = document as Document & {
    caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
  };
  const position = doc.caretPositionFromPoint?.(x, y);
  const range = position ? null : document.caretRangeFromPoint?.(x, y);
  const node = position?.offsetNode ?? range?.startContainer ?? null;
  const offset = position?.offset ?? range?.startOffset ?? 0;
  const leaf = sourceLeaf(node);
  if (!leaf || leaf.dataset.sentenceId !== props.sentence.id) return null;
  // An inline image is one unit: a click on it addresses its start, never its inside.
  if (leaf.dataset.imageStart !== undefined) return leafStart(leaf);
  return leafStart(leaf) + offset;
}

function onMenu(event: MouseEvent) {
  event.preventDefault();
  const ranges: TextRange[] = ctx.root.value
    ? selectedSourceRanges(ctx.root.value, window.getSelection())
    : [];
  emit("select");
  emit(
    "menu",
    {
      blockId: props.block.id,
      sentenceId: props.sentence.id,
      offset: caretOffset(event.clientX, event.clientY),
      ranges,
    },
    event.clientX,
    event.clientY,
  );
}

function onSourceClick(event: MouseEvent) {
  const marker = (event.target as HTMLElement).closest<HTMLElement>("[data-note-id]");
  if (marker?.dataset.noteId) emit("note", marker.dataset.noteId);
  else if (!window.getSelection()?.toString()) emit("select");
}

const translatorLabel = { ai: "AI", mt: "机翻", human: "" } as const;
</script>

<template>
  <div
    ref="row"
    class="sentence-row"
    :class="{
      'sentence-row--active': active,
      'sentence-row--inline': sentenceIndex > 0 && !sentence.line_start,
    }"
    :data-row="sentence.id"
  >
    <div
      class="source-cell"
      :style="{ textAlign: block.layout?.align ?? 'start' }"
      :class="{ 'source-cell--indent': sentence.indent }"
      @click="onSourceClick"
      @contextmenu="onMenu"
    >
      <AuthoredSentence v-if="sentence.text" :sentence="sentence" :notes="notes" />
      <p v-else class="source-empty">（空句）</p>
    </div>
    <div class="target-cell">
      <textarea
        ref="input"
        v-model="draft"
        rows="1"
        spellcheck="false"
        :style="{ textAlign: block.layout?.align ?? 'start' }"
        :aria-label="`译文：${sentence.text.slice(0, 20)}`"
        placeholder="输入译文"
        @focus="emit('select')"
        @blur="commit"
        @keydown="onKeydown"
      />
      <span
        v-if="sentence.translation && translatorLabel[sentence.translation.translator]"
        class="origin-tag"
        :title="
          sentence.translation.translator === 'ai' ? 'AI 生成，修改后变为人工译文' : '机器翻译'
        "
        >{{ translatorLabel[sentence.translation.translator] }}</span
      >
    </div>
  </div>
</template>

<style scoped>
.sentence-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  scroll-margin: 56px 0 30vh;
}
.sentence-row--active {
  background: var(--r-focus);
}
.source-cell,
.target-cell {
  min-width: 0;
  padding: 10px 24px;
}
.source-cell {
  position: relative;
  color: var(--r-text);
  font-family: var(--font-reader);
  font-size: var(--editor-font-size, 17px);
  line-height: 1.8;
  cursor: text;
}
.sentence-row--inline .source-cell {
  padding-left: 34px;
}
.sentence-row--inline .source-cell::before {
  content: "↳";
  position: absolute;
  left: 18px;
  color: var(--r-text-faint);
  font-size: 12px;
}
.source-cell--indent :deep(.authored-sentence) {
  text-indent: 2em;
}
.source-cell :deep(.authored-sentence) {
  margin: 0;
}
.source-empty {
  margin: 0;
  color: var(--r-text-faint);
  font-size: 13px;
}
.target-cell {
  position: relative;
  border-left: 1px solid var(--r-border);
}
.target-cell textarea {
  display: block;
  width: calc(100% + 18px);
  margin: -5px -9px;
  padding: 4px 8px;
  resize: none;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  color: var(--r-text);
  background: transparent;
  font-family: var(--font-ui);
  font-size: calc(var(--editor-font-size, 17px) * 0.88);
  line-height: 1.8;
  transition:
    border-color var(--transition-base),
    background var(--transition-base);
}
/* The box grows with its text natively; no script measures it. */
@supports (field-sizing: content) {
  .target-cell textarea {
    field-sizing: content;
    overflow: hidden;
  }
}
.target-cell textarea:hover {
  border-color: var(--r-border);
}
.target-cell textarea:focus {
  border-color: var(--r-accent);
  outline: none;
  background: var(--r-input-bg);
}
.target-cell textarea::placeholder {
  color: var(--r-text-faint);
}
.origin-tag {
  position: absolute;
  top: 12px;
  right: 8px;
  border-radius: var(--radius-xs);
  padding: 0 5px;
  color: var(--r-accent);
  background: var(--r-chip-bg);
  font: 600 10px/16px var(--font-label);
}
</style>
