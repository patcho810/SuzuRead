<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Block, Sentence, Token } from "../../../types/srpkg";
import type { TextRange } from "../../../types/layout";
import type { BookPage, PageGeometry } from "../model/types";
import type { NumberedNote } from "../model/annotations";
import { paginate } from "../model/paginate";
import { measureDocument, type MeasuredDocument } from "../dom/measureDocument";
import { renderPageBody, renderPageNotes } from "../dom/page";
import { selectedSourceRanges } from "../dom/selection";
import CompositionViewer from "./CompositionViewer.vue";
import type { MeasuredContent } from "../dom/measureDocument";
import type { RenderContext } from "../dom/content";
import {
  pagePosition,
  pageForTarget,
  type PagePosition,
  type PageTarget,
} from "../model/pagePositions";
import "../book-layout.css";

const props = defineProps<{
  blocks: Block[];
  bilingual: boolean;
  layoutKey: string;
  assetUrl: (path: string) => string;
  focusedSentenceId?: string | null;
  initialTarget?: PageTarget;
}>();
const emit = defineEmits<{
  (event: "ask-token", token: Token, sentence: Sentence, anchor: DOMRect): void;
  (event: "select-sentence", sentence: Sentence): void;
  (event: "selection-menu", ranges: TextRange[], x: number, y: number): void;
  (event: "boundary", direction: number): void;
  (event: "page-change", position: PagePosition): void;
}>();

const viewport = ref<HTMLElement | null>(null);
const measureHost = ref<HTMLElement | null>(null);
const bodyHost = ref<HTMLElement | null>(null);
const noteHost = ref<HTMLElement | null>(null);
const pages = ref<BookPage[]>([]);
const pageIndex = ref(0);
const busy = ref(false);
const error = ref<string | null>(null);
const activeNote = ref<NumberedNote | null>(null);
const dialogNote = ref<NumberedNote | null>(null);
const noteDialog = ref<HTMLDialogElement | null>(null);
const currentPage = computed(() => pages.value[pageIndex.value]);
const enlargedContent = ref<MeasuredContent | null>(null);
const enlargedContext = ref<RenderContext | null>(null);
const scalableUnits = ref<Array<{ id: string; label: string }>>([]);
let documentLayout: MeasuredDocument | null = null;
let geometry: PageGeometry | null = null;
let observer: ResizeObserver | null = null;
let controller: AbortController | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let pinnedNote: string | null = null;
let pendingTarget: PageTarget | null = props.initialTarget ?? "start";

function anchor(): PagePosition {
  return pagePosition(pages.value, pageIndex.value, documentLayout);
}

function jumpTo(target: PageTarget) {
  if (busy.value || timer || !documentLayout) {
    pendingTarget = target;
    return;
  }
  pageIndex.value = pageForTarget(pages.value, documentLayout, target);
}

function showFullNote() {
  dialogNote.value = activeNote.value;
  noteDialog.value?.showModal();
}

function turnPage(direction: number) {
  if (busy.value || timer || !pages.value.length) return;
  const next = pageIndex.value + direction;
  if (next < 0 || next >= pages.value.length) emit("boundary", direction);
  else pageIndex.value = next;
}

function markNote(id: string | null) {
  activeNote.value = documentLayout?.notes.find((note) => note.id === id) ?? null;
  for (const node of bodyHost.value?.querySelectorAll<HTMLElement>("[data-note-ranges]") ?? []) {
    const ids = JSON.parse(node.dataset.noteRanges ?? "[]") as string[];
    node.classList.toggle("book-note-active", id !== null && ids.includes(id));
  }
  for (const node of noteHost.value?.querySelectorAll<HTMLElement>("[data-note-id]") ?? []) {
    node.classList.toggle("book-note-active", node.dataset.noteId === id);
  }
}

function markFocus() {
  for (const node of bodyHost.value?.querySelectorAll<HTMLElement>(".book-sentence") ?? []) {
    node.classList.toggle(
      "book-sentence-focused",
      node.dataset.sentenceId === props.focusedSentenceId,
    );
  }
}

function renderPage() {
  const page = currentPage.value;
  if (!bodyHost.value || !noteHost.value) return;
  if (!page || !documentLayout || !geometry) {
    bodyHost.value.replaceChildren();
    noteHost.value.replaceChildren();
    scalableUnits.value = [];
    return;
  }
  bodyHost.value.replaceChildren(renderPageBody(page, documentLayout, geometry, props.assetUrl));
  noteHost.value.replaceChildren(renderPageNotes(page, documentLayout));
  noteHost.value.style.top = `${page.notesTop}px`;
  noteHost.value.style.gap = `${geometry.noteGap}px`;
  markNote(pinnedNote);
  markFocus();
  scalableUnits.value = page.units.flatMap((unit) => {
    const item = documentLayout!.content.get(unit.unitId)!;
    return (item.content.kind === "composition" || item.content.kind === "image") &&
      unit.scale * item.baseScale < 0.99
      ? [{ id: unit.unitId, label: item.content.kind === "image" ? "放大插图" : "放大特殊排版" }]
      : [];
  });
  emit("page-change", anchor());
}

function enlarge(id: string) {
  if (!documentLayout || !geometry) return;
  enlargedContext.value = {
    notes: documentLayout.notes,
    gridStep: geometry.gridStep,
    assetUrl: props.assetUrl,
  };
  enlargedContent.value = documentLayout.content.get(id) ?? null;
}

async function repaginate() {
  if (!viewport.value || !measureHost.value) return;
  controller?.abort();
  const request = new AbortController();
  controller = request;
  const previous = anchor();
  busy.value = true;
  error.value = null;
  try {
    const style = getComputedStyle(viewport.value);
    const fontSize = Number.parseFloat(style.fontSize);
    const gridStep = Number.parseFloat(style.lineHeight);
    const height = Math.floor(viewport.value.clientHeight / gridStep) * gridStep;
    if (height < gridStep * 3 || viewport.value.clientWidth < fontSize * 6) {
      throw new Error("阅读区域太小，请放大窗口或减小字号。");
    }
    const nextGeometry = {
      height,
      gridStep,
      footnoteFraction: 1 / 3,
      footnoteGap: gridStep / 2,
      noteGap: fontSize / 3,
    };
    const nextDocument = await measureDocument({
      blocks: props.blocks,
      bilingual: props.bilingual,
      width: viewport.value.clientWidth,
      paragraphGap: Number.parseFloat(style.getPropertyValue("--reader-para-gap")) || 22,
      geometry: nextGeometry,
      host: measureHost.value,
      assetUrl: props.assetUrl,
      signal: request.signal,
    });
    request.signal.throwIfAborted();
    const nextPages = paginate(nextDocument.units, nextDocument.measuredNotes, nextGeometry);
    documentLayout = nextDocument;
    geometry = nextGeometry;
    pages.value = nextPages;
    pageIndex.value = pageForTarget(nextPages, nextDocument, pendingTarget ?? previous);
    pendingTarget = null;
    await nextTick();
    request.signal.throwIfAborted();
    renderPage();
  } catch (cause) {
    if (!request.signal.aborted)
      error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (controller === request) busy.value = false;
  }
}

function scheduleLayout() {
  controller?.abort();
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => {
    timer = null;
    void repaginate();
  }, 100);
}

function handleClick(event: MouseEvent) {
  const target = event.target as HTMLElement;
  const noteId = target.closest<HTMLElement>("[data-note-id]")?.dataset.noteId;
  if (noteId) {
    pinnedNote = pinnedNote === noteId ? null : noteId;
    markNote(pinnedNote);
    return;
  }
  if (window.getSelection()?.toString()) return;
  const source = target.closest<HTMLElement>("[data-sentence-id]");
  const sentence = props.blocks
    .flatMap((block) => block.sentences)
    .find((item) => item.id === source?.dataset.sentenceId);
  if (!sentence) return;
  const tokenNode = target.closest<HTMLElement>("[data-token-start]");
  const token =
    tokenNode && sentence.tokens.find((item) => item.s === Number(tokenNode.dataset.tokenStart));
  if (token && tokenNode) emit("ask-token", token, sentence, tokenNode.getBoundingClientRect());
  else emit("select-sentence", sentence);
}

function handleHover(event: MouseEvent | FocusEvent) {
  const target = event.target as HTMLElement;
  markNote(target.closest<HTMLElement>("[data-note-id]")?.dataset.noteId ?? pinnedNote);
}

function selectionMenu(event: MouseEvent) {
  const ranges = bodyHost.value ? selectedSourceRanges(bodyHost.value, window.getSelection()) : [];
  if (ranges.length) {
    event.preventDefault();
    emit("selection-menu", ranges, event.clientX, event.clientY);
  }
}

watch(() => [props.blocks, props.bilingual, props.layoutKey], scheduleLayout, { deep: true });
watch(pageIndex, () => {
  pinnedNote = null;
  renderPage();
});
watch(() => props.focusedSentenceId, markFocus);
onMounted(() => {
  observer = new ResizeObserver(scheduleLayout);
  if (viewport.value) observer.observe(viewport.value);
  scheduleLayout();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  controller?.abort();
  if (timer) clearTimeout(timer);
});
defineExpose({ jumpTo, turnPage, anchor, repaginate });
</script>

<template>
  <section class="book-pages book-layout" :aria-busy="busy">
    <div class="book-pages__status" role="status">
      <span v-if="busy">正在分页…</span>
      <span v-else-if="currentPage?.continuation">注释续页</span>
    </div>
    <div ref="viewport" class="book-pages__viewport">
      <div ref="measureHost" class="book-measure" aria-hidden="true" inert />
      <div
        v-show="!error"
        class="book-pages__sheet"
        @click="handleClick"
        @mouseover="handleHover"
        @mouseleave="markNote(pinnedNote)"
        @focusin="handleHover"
        @contextmenu="selectionMenu"
      >
        <div ref="bodyHost" class="book-pages__body" />
        <aside
          ref="noteHost"
          class="book-pages__notes"
          aria-label="本页注释"
          :class="{ 'has-notes': currentPage?.notes.length }"
        />
      </div>
      <div v-if="error" class="book-pages__error" role="alert">
        {{ error }}<button type="button" @click="repaginate">重新排版</button>
      </div>
    </div>
    <footer class="book-pages__navigation">
      <button type="button" :disabled="busy" @click="turnPage(-1)">上一页</button>
      <span>{{ pages.length ? pageIndex + 1 : 0 }} / {{ pages.length }}</span>
      <button type="button" :disabled="busy" @click="turnPage(1)">下一页</button>
      <button v-if="activeNote" type="button" @click="showFullNote">
        查看完整注释 {{ activeNote.number }}
      </button>
      <button v-for="unit in scalableUnits" :key="unit.id" type="button" @click="enlarge(unit.id)">
        {{ unit.label }}
      </button>
    </footer>
    <dialog ref="noteDialog" class="book-note-dialog">
      <form method="dialog"><button aria-label="关闭注释">关闭</button></form>
      <p>{{ dialogNote?.text }}</p>
    </dialog>
    <CompositionViewer
      :content="enlargedContent"
      :context="enlargedContext"
      @close="enlargedContent = null"
    />
  </section>
</template>

<style scoped>
.book-pages {
  height: 100%;
  min-height: 240px;
  display: flex;
  flex-direction: column;
  padding: 12px var(--reader-page-padding, 24px);
  box-sizing: border-box;
}
.book-pages__status {
  min-height: 24px;
  font: 12px/24px var(--font-ui);
  color: var(--r-text-dim);
}
.book-pages__viewport {
  position: relative;
  flex: 1;
  min-height: 0;
  width: min(100%, 780px);
  margin-inline: auto;
}
.book-measure {
  position: absolute;
  top: 0;
  left: 0;
  visibility: hidden;
  pointer-events: none;
}
.book-pages__sheet,
.book-pages__body {
  position: absolute;
  inset: 0;
}
.book-pages__body :deep(.book-page-unit) {
  position: absolute;
  left: 0;
  transform-origin: top left;
}
.book-pages__notes {
  position: absolute;
  width: 100%;
  display: flex;
  flex-direction: column;
}
.book-pages__notes.has-notes::before {
  content: "";
  position: absolute;
  top: -8px;
  width: 100%;
  border-top: 1px solid var(--r-border);
}
.book-pages__notes :deep(.book-footnote-row) {
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr);
}
.book-pages__notes :deep(button) {
  border: 0;
  padding: 0;
  align-self: start;
  color: var(--r-accent);
  background: transparent;
  font: 0.65em/1.8 var(--font-ui);
  cursor: pointer;
}
.book-pages__navigation {
  min-height: 44px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 12px;
  font: 13px/1.5 var(--font-ui);
}
.book-pages__navigation button,
.book-pages__error button,
.book-note-dialog button {
  padding: 5px 10px;
  color: var(--r-text);
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 5px;
  cursor: pointer;
}
.book-pages__error {
  padding: 24px;
  font: 14px/1.8 var(--font-ui);
  display: flex;
  flex-direction: column;
  gap: 16px;
  align-items: start;
}
.book-note-dialog {
  max-width: min(600px, 80vw);
  max-height: 75vh;
  color: var(--r-text);
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 8px;
  padding: 20px;
  font: 16px/1.8 var(--font-ui);
}
.book-note-dialog p {
  white-space: pre-wrap;
}
</style>
