<script setup lang="ts">
// 逐句对照的编辑区。章节按约 2500 字切成若干段，只渲染视口附近的段（与阅读页同一思路），
// 所以一章几万句也能立即打开；每句自管草稿，打字只重绘这一行。
import { computed, nextTick, provide, ref, watch } from "vue";
import type { Chapter } from "../../../types/srpkg";
import { numberedNotes, type NumberedNote } from "../../book-layout/model/annotations";
import { splitSections } from "../../reader/model/flowSections";
import { selectedPassage } from "../../reader/model/selectedPassage";
import { selectedSourceRanges } from "../../book-layout/dom/selection";
import { buildTranslationRows } from "../model/translationRows";
import type { SourceTarget } from "../model/sourceMenu";
import CanvasSection from "./canvas/CanvasSection.vue";
import { canvasKey, type CanvasContext } from "./canvas/canvasContext";

export interface RowSelection {
  blockId: string;
  sentenceId: string;
}

const props = defineProps<{
  chapter: Chapter;
  sourceLang?: string;
  targetLang?: string;
  initialSelection?: { blockId: string; sentenceId: string | null } | null;
}>();
const emit = defineEmits<{
  (e: "save-translation", blockId: string, sentenceId: string, text: string): void;
  (e: "select-sentence", selection: RowSelection | null): void;
  (e: "source-menu", target: SourceTarget, x: number, y: number): void;
  (e: "edit-note", blockId: string, noteId: string): void;
}>();

const SECTION_CHARS = 2500;
const root = ref<HTMLElement | null>(null);
const ctx: CanvasContext = { root, rows: new Map(), forcedSection: ref(null), rowHeight: ref(64) };
provide(canvasKey, ctx);

const sections = computed(() =>
  splitSections(props.chapter.blocks, true, SECTION_CHARS).map((section) => {
    const blocks = props.chapter.blocks.slice(section.start, section.end);
    return {
      ...section,
      blocks,
      sentenceCount: blocks.reduce((sum, block) => sum + Math.max(1, block.sentences.length), 0),
    };
  }),
);
/** Reading order of sentences, with the section that holds each one. */
const order = computed(() => {
  const rows = buildTranslationRows(props.chapter);
  const sectionOfBlock = new Map<string, number>();
  sections.value.forEach((section, index) => {
    for (const block of section.blocks) sectionOfBlock.set(block.id, index);
  });
  const index = new Map(rows.map((row, i) => [row.sentence.id, i]));
  return { rows, index, sectionOfBlock };
});
const notesByBlock = computed(() => {
  const map = new Map<string, NumberedNote[]>();
  for (const note of numberedNotes(props.chapter.blocks)) {
    if (!map.has(note.blockId)) map.set(note.blockId, []);
    map.get(note.blockId)!.push(note);
  }
  return map;
});

const selected = ref<RowSelection | null>(null);
const selectedSection = computed(() =>
  selected.value ? (order.value.sectionOfBlock.get(selected.value.blockId) ?? -1) : -1,
);

const languageName = (lang?: string) =>
  ({ ja: "日语", en: "英语", zh: "中文" })[lang?.toLowerCase().split(/[-_]/)[0] ?? ""] ??
  lang ??
  "";

function commitActive() {
  if (selected.value) ctx.rows.get(selected.value.sentenceId)?.commit();
}

function selectSentence(blockId: string, sentenceId: string) {
  if (selected.value?.sentenceId === sentenceId) return;
  commitActive();
  selected.value = { blockId, sentenceId };
}

/** Make sure the selected row is rendered, then bring it into view. */
async function scrollToSelection(block: "center" | "nearest" = "nearest") {
  if (!selected.value) return;
  ctx.forcedSection.value = selectedSection.value;
  await nextTick();
  ctx.rows.get(selected.value.sentenceId)?.element()?.scrollIntoView({ block });
}

async function move(fromId: string, direction: 1 | -1, caret: "start" | "end") {
  const next = order.value.rows[(order.value.index.get(fromId) ?? -1) + direction];
  if (!next) return;
  selectSentence(next.blockId, next.sentence.id);
  await scrollToSelection();
  ctx.rows.get(next.sentence.id)?.focus(caret);
}

// Opening a chapter: restore the last position and show it in the middle.
watch(
  () => props.chapter.chapter_id,
  () => {
    const rows = order.value.rows;
    const initial = rows[order.value.index.get(props.initialSelection?.sentenceId ?? "") ?? -1];
    const first = initial ?? rows[0];
    selected.value = first ? { blockId: first.blockId, sentenceId: first.sentence.id } : null;
    void nextTick(() => scrollToSelection("center"));
  },
  { immediate: true },
);
// Structural edits can move or remove the selected sentence.
watch(order, ({ rows, index }) => {
  const current = selected.value && rows[index.get(selected.value.sentenceId) ?? -1];
  const keep = current ?? rows[0];
  if (
    keep &&
    (keep.sentence.id !== selected.value?.sentenceId || keep.blockId !== selected.value?.blockId)
  )
    selected.value = { blockId: keep.blockId, sentenceId: keep.sentence.id };
});
watch(selected, (value) => emit("select-sentence", value), { immediate: true });

defineExpose({ commitActive, selectSentence, scrollToSelection });

/**
 * Copying from the source column yields the original text only (no readings or note
 * numbers; inline images give their stand-in text). Translation inputs copy natively.
 */
function onCopy(event: ClipboardEvent) {
  if ((event.target as HTMLElement | null)?.closest?.("textarea, input")) return;
  if (!root.value || !event.clipboardData) return;
  const ranges = selectedSourceRanges(root.value, window.getSelection());
  const passage = ranges.length ? selectedPassage(props.chapter.blocks, ranges) : null;
  if (!passage) return;
  event.clipboardData.setData("text/plain", passage.text);
  event.preventDefault();
}
</script>

<template>
  <div ref="root" class="translation-canvas" @copy="onCopy">
    <header class="canvas-head">
      <span>{{ languageName(sourceLang) }}原文</span>
      <span>{{ languageName(targetLang) }}译文</span>
    </header>
    <CanvasSection
      v-for="(section, index) in sections"
      :key="`${section.start}:${section.end}`"
      :index="index"
      :blocks="section.blocks"
      :first-block="section.start"
      :sentence-count="section.sentenceCount"
      :active-id="selectedSection === index ? (selected?.sentenceId ?? null) : null"
      :notes-by-block="notesByBlock"
      @select="selectSentence"
      @save="(b, s, t) => emit('save-translation', b, s, t)"
      @move="move"
      @menu="(target, x, y) => emit('source-menu', target, x, y)"
      @note="(b, n) => emit('edit-note', b, n)"
    />
    <div class="canvas-tail" />
  </div>
</template>

<style scoped>
.translation-canvas {
  height: 100%;
  min-width: 0;
  overflow-y: auto;
  overflow-anchor: auto;
}
.canvas-head {
  position: sticky;
  z-index: 2;
  top: 0;
  height: 36px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  border-bottom: 1px solid var(--r-border);
  color: var(--r-text-faint);
  background: var(--r-bg);
  font: 600 11px var(--font-label);
  letter-spacing: 0.06em;
}
.canvas-head span {
  display: flex;
  align-items: center;
  padding: 0 24px;
}
.canvas-tail {
  height: 40vh;
}
</style>
