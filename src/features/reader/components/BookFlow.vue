<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  type CSSProperties,
} from "vue";
import { ChevronLeft, ChevronRight } from "@lucide/vue";
import type { Block, Sentence, Token } from "../../../types/srpkg";
import type { TextLocation, TextRange } from "../../../types/layout";
import { numberedNotes, type NumberedNote } from "../../book-layout/model/annotations";
import { leafStart, selectedSourceRanges } from "../../book-layout/dom/selection";
import { selectedPassage } from "../model/selectedPassage";
import { renderBlock } from "../dom/renderBlock";
import {
  sectionOfBlock,
  splitSections,
  targetBlockIndex,
  type FlowSection,
  type FlowTarget,
} from "../model/flowSections";
import { resolveFocusTranslation, type ReaderFocus } from "../model/focusNavigation";
import FocusNoteBody from "./FocusNoteBody.vue";
import "../../book-layout/book-layout.css";

const props = defineProps<{
  blocks: Block[];
  bilingual: boolean;
  interlinear: boolean;
  /** Enables the unified focus-centered reading canvas and margin/bottom translation note. */
  focusMode?: boolean;
  /** Whether to visually draw the focus bar & sentence highlighter. */
  showFocus?: boolean;
  activeFocus?: ReaderFocus | null;
  showTranslation?: boolean;
  /** Horizontal pages (browser columns) instead of continuous scrolling. */
  paged: boolean;
  /** Changes whenever typography changes, so paged layout can be re-measured. */
  layoutKey: string;
  assetUrl: (path: string) => string;
  focusedSentenceId?: string | null;
  initialTarget?: FlowTarget;
}>();
const emit = defineEmits<{
  (event: "ask-token", token: Token, sentence: Sentence, anchor: DOMRect): void;
  (event: "select-sentence", sentence: Sentence): void;
  (event: "focus-click", blockId: string, sentenceId: string | null): void;
  (event: "scroll-focus", blockId: string): void;
  (event: "selection-menu", ranges: TextRange[], x: number, y: number): void;
  (event: "boundary", direction: number): void;
  (event: "position", location: TextLocation, ratio: number): void;
}>();

/** Characters per lazily rendered section. Paged windows are larger to avoid short pages. */
const SCROLL_BUDGET = 3000;
const PAGED_BUDGET = 15000;

const rootEl = ref<HTMLElement | null>(null);
const viewport = ref<HTMLElement | null>(null);
const columnEl = ref<HTMLElement | null>(null);
const content = ref<HTMLElement | null>(null);
const marginNoteEl = ref<HTMLElement | null>(null);
const page = ref(0);
const pageCount = ref(1);
const paneWidth = ref(0);
const marginBox = ref<{ top: number; left: number; width: number } | null>(null);
const openNote = ref<{ note: NumberedNote; rect: DOMRect } | null>(null);

const MARGIN_NOTE_MIN_WIDTH = 1040;
const useMarginNote = computed(
  () => Boolean(props.focusMode) && !props.paged && paneWidth.value >= MARGIN_NOTE_MIN_WIDTH,
);
const activeTranslation = computed(() =>
  props.focusMode && props.showTranslation
    ? resolveFocusTranslation(props.blocks, props.activeFocus ?? null)
    : null,
);

let marginRaf = 0;
let scrollFocusRaf = 0;
let suppressScrollUntil = 0;

function markProgrammaticScroll(smooth = false) {
  suppressScrollUntil = performance.now() + (smooth ? 550 : 150);
}

function clearProgrammaticScroll() {
  suppressScrollUntil = 0;
}

let sections: FlowSection[] = [];
let notes: NumberedNote[] = [];
let sentences = new Map<string, Sentence>();
let sectionEls: HTMLElement[] = [];
let currentSection = -1;
let lastLocation: TextLocation | null =
  typeof props.initialTarget === "object" ? props.initialTarget : null;
let measuredChars = 0;
let measuredPixels = 0;
let observer: IntersectionObserver | null = null;
let resizeObserver: ResizeObserver | null = null;
let highlightStyle: HTMLStyleElement | null = null;
let reportTimer: ReturnType<typeof setTimeout> | null = null;
let resizeTimer: ReturnType<typeof setTimeout> | null = null;
let wheelLocked = false;

function renderSection(index: number): HTMLElement[] {
  const section = sections[index];
  return props.blocks.slice(section.start, section.end).map((block, offset) =>
    renderBlock(block, {
      bilingual: props.bilingual,
      interlinear: props.interlinear,
      notes,
      assetUrl: props.assetUrl,
      firstInChapter: section.start + offset === 0,
      previousBreakAfter: props.blocks[section.start + offset - 1]?.layout?.page_break_after,
    }),
  );
}

// ---- Scroll mode: sections are placeholders until they come near the viewport ----

function estimateHeight(section: FlowSection): number {
  if (measuredChars) return (section.chars * measuredPixels) / measuredChars;
  const style = getComputedStyle(content.value!);
  const font = Number.parseFloat(style.fontSize) || 20;
  const line = Number.parseFloat(style.lineHeight) || font * 1.75;
  const width = Math.max(font, content.value!.clientWidth);
  return Math.ceil((section.chars * font) / width) * line + (section.end - section.start) * line;
}

function fill(index: number) {
  const element = sectionEls[index];
  if (!element || element.dataset.filled) return;
  element.replaceChildren(...renderSection(index));
  element.style.height = "";
  element.dataset.filled = "1";
  measuredChars += sections[index].chars;
  measuredPixels += element.offsetHeight;
}

function release(index: number) {
  const element = sectionEls[index];
  if (!element?.dataset.filled) return;
  element.style.height = `${element.offsetHeight}px`;
  element.replaceChildren();
  delete element.dataset.filled;
}

function buildScroll() {
  observer?.disconnect();
  sectionEls = sections.map((_, index) => {
    const element = document.createElement("div");
    element.className = "flow-section";
    element.dataset.index = String(index);
    return element;
  });
  content.value!.replaceChildren(...sectionEls);
  sectionEls.forEach((element, index) => {
    element.style.height = `${estimateHeight(sections[index])}px`;
  });
  observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const index = Number((entry.target as HTMLElement).dataset.index);
        if (entry.isIntersecting) fill(index);
        else release(index);
      }
    },
    { root: viewport.value, rootMargin: "150% 0px" },
  );
  for (const element of sectionEls) observer.observe(element);
}

function reestimate() {
  sectionEls.forEach((element, index) => {
    if (!element.dataset.filled) element.style.height = `${estimateHeight(sections[index])}px`;
  });
}

// ---- Paged mode: one section at a time, laid out by CSS columns ----

function pageStep(): number {
  const host = content.value!;
  return host.clientWidth + (Number.parseFloat(getComputedStyle(host).columnGap) || 0);
}

function measurePages() {
  const host = content.value!;
  const gap = Number.parseFloat(getComputedStyle(host).columnGap) || 0;
  pageCount.value = Math.max(1, Math.round((host.scrollWidth + gap) / pageStep()));
  page.value = Math.min(page.value, pageCount.value - 1);
}

function showSection(index: number) {
  currentSection = index;
  page.value = 0;
  content.value!.replaceChildren(...renderSection(index));
  measurePages();
}

function pageOf(element: HTMLElement): number {
  const left = content.value!.getBoundingClientRect().left;
  const rect = element.getClientRects()[0] ?? element.getBoundingClientRect();
  return Math.min(
    pageCount.value - 1,
    Math.max(0, Math.floor((rect.left - left + 1) / pageStep())),
  );
}

// ---- Locations ----

function locate(target: TextLocation): HTMLElement | null {
  const host = content.value!;
  if (target.sentenceId) {
    const offset = target.textKind === "translation" ? 0 : target.offset;
    // Text leaves and inline image units, in reading order; an offset inside an image
    // lands on the image.
    const id = CSS.escape(target.sentenceId);
    const leaves = host.querySelectorAll<HTMLElement>(
      `[data-sentence-id="${id}"][data-source-start], [data-sentence-id="${id}"][data-image-start]`,
    );
    let best: HTMLElement | null = leaves[0] ?? null;
    for (const leaf of leaves) {
      if (leafStart(leaf) <= offset) best = leaf;
      else break;
    }
    if (best) return best;
  }
  return target.blockId
    ? host.querySelector<HTMLElement>(`[data-block-id="${CSS.escape(target.blockId)}"]`)
    : null;
}

function locateFocusElement(focus: ReaderFocus): HTMLElement | null {
  const host = content.value;
  if (!host) return null;
  if (focus.sentenceId) {
    const sentenceEl = host.querySelector<HTMLElement>(
      `.book-sentence[data-sentence-id="${CSS.escape(focus.sentenceId)}"]`,
    );
    if (sentenceEl) return sentenceEl;
  }
  return host.querySelector<HTMLElement>(`[data-block-id="${CSS.escape(focus.blockId)}"]`);
}

/** Visible content bounds of a focused block or sentence, excluding blank padding above/below. */
function focusContentRect(focus: ReaderFocus): DOMRect | null {
  const element = locateFocusElement(focus);
  if (!element) return null;
  if (focus.sentenceId) return element.getBoundingClientRect();
  const children = element.querySelectorAll<HTMLElement>(".book-source, .book-image");
  if (!children.length) return element.getBoundingClientRect();
  const first = children[0].getBoundingClientRect();
  const last = children[children.length - 1].getBoundingClientRect();
  return new DOMRect(
    first.left,
    first.top,
    first.width,
    Math.max(first.height, last.bottom - first.top),
  );
}

function centerFocus(focus: ReaderFocus, instant = false) {
  const view = viewport.value;
  if (!view || !content.value || !sections.length) return;
  const target: TextLocation = {
    blockId: focus.blockId,
    sentenceId: focus.sentenceId,
    offset: 0,
  };
  const index = sectionOfBlock(sections, targetBlockIndex(props.blocks, target));
  if (props.paged) {
    if (index !== currentSection) showSection(index);
    const element = locateFocusElement(focus) ?? locate(target);
    if (element) page.value = pageOf(element);
    scheduleReport();
    return;
  }
  fill(index);
  const rect = focusContentRect(focus);
  if (!rect) return;
  const viewRect = view.getBoundingClientRect();
  // Optical vertical center band (~40% from top); very tall blocks anchor by their top edge.
  const anchorY = rect.height > view.clientHeight * 0.38 ? rect.top : rect.top + rect.height / 2;
  const desiredY =
    rect.height > view.clientHeight * 0.38
      ? viewRect.top + view.clientHeight * 0.24
      : viewRect.top + view.clientHeight * 0.4;
  const delta = anchorY - desiredY;
  if (Math.abs(delta) > 2) {
    const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    const smooth = !instant && !reduced && Math.abs(delta) < view.clientHeight * 1.6;
    markProgrammaticScroll(smooth);
    if (smooth) view.scrollBy({ top: delta, behavior: "smooth" });
    else view.scrollTop += delta;
  }
  scheduleMarginSync();
  scheduleReport();
}

function syncMarginPosition() {
  marginRaf = 0;
  if (!useMarginNote.value || !activeTranslation.value || !props.activeFocus) {
    marginBox.value = null;
    return;
  }
  const root = rootEl.value;
  const column = columnEl.value;
  const elRect = focusContentRect(props.activeFocus);
  if (!root || !column || !elRect) {
    marginBox.value = null;
    return;
  }
  const rootRect = root.getBoundingClientRect();
  const colRect = column.getBoundingClientRect();
  // Hide margin note if the focused block has been scrolled completely out of the viewport.
  if (elRect.bottom < rootRect.top + 8 || elRect.top > rootRect.bottom - 8) {
    marginBox.value = null;
    return;
  }
  const availableRight = rootRect.right - colRect.right;
  const gap = Math.min(48, Math.max(28, Math.round(availableRight * 0.12)));
  const width = Math.min(340, Math.max(220, Math.floor(availableRight - gap - 24)));
  const left = Math.round(colRect.right - rootRect.left + gap);
  const noteHeight = marginNoteEl.value?.offsetHeight ?? 88;
  const rawTop = elRect.top - rootRect.top;
  const maxTop = Math.max(24, rootRect.height - noteHeight - 24);
  const top = Math.round(Math.min(maxTop, Math.max(24, rawTop)));
  marginBox.value = { top, left, width };
}

function scheduleMarginSync() {
  if (marginRaf) return;
  marginRaf = requestAnimationFrame(syncMarginPosition);
}

function jumpTo(target: FlowTarget, at = 0.3) {
  const view = viewport.value;
  if (!view || !content.value || !sections.length) return;
  const index =
    target === "start"
      ? 0
      : target === "end"
        ? sections.length - 1
        : sectionOfBlock(sections, targetBlockIndex(props.blocks, target));
  if (props.paged) {
    if (index !== currentSection) showSection(index);
    if (target === "start") page.value = 0;
    else if (target === "end") page.value = pageCount.value - 1;
    else {
      const element = locate(target);
      page.value = element ? pageOf(element) : 0;
    }
  } else {
    fill(index);
    markProgrammaticScroll(false);
    if (target === "start") view.scrollTop = 0;
    else if (target === "end") view.scrollTop = view.scrollHeight;
    else {
      const element = locate(target);
      // Readers look at the middle of the screen: by default land the target a third down.
      if (element)
        view.scrollTop +=
          element.getBoundingClientRect().top -
          view.getBoundingClientRect().top -
          view.clientHeight * at;
    }
  }
  scheduleReport();
}

function firstVisibleSentence(): HTMLElement | null {
  const host = content.value!;
  if (props.paged) {
    const left = host.getBoundingClientRect().left;
    const step = pageStep();
    for (const element of host.querySelectorAll<HTMLElement>(".book-sentence, .book-image")) {
      for (const rect of element.getClientRects()) {
        const index = Math.floor((rect.left - left + 1) / step);
        if (index === page.value) return element;
        if (index > page.value) return null;
      }
    }
    return null;
  }
  const top = viewport.value!.getBoundingClientRect().top + 4;
  for (const section of sectionEls) {
    if (!section.dataset.filled || section.getBoundingClientRect().bottom <= top) continue;
    for (const element of section.querySelectorAll<HTMLElement>(".book-sentence, .book-image")) {
      if (element.getBoundingClientRect().bottom > top) return element;
    }
  }
  return null;
}

function currentLocation(): TextLocation | null {
  const element = firstVisibleSentence();
  if (!element) return null;
  return {
    blockId: element.closest<HTMLElement>("[data-block-id]")?.dataset.blockId ?? null,
    sentenceId: element.dataset.sentenceId ?? null,
    offset: 0,
  };
}

/** Pick the visible block/sentence closest to the optical center band (~40% down). */
function centerLocation(at = 0.4): TextLocation | null {
  if (props.paged) return currentLocation();
  const view = viewport.value;
  if (!view) return null;
  const viewRect = view.getBoundingClientRect();
  if (view.scrollTop <= 4) return currentLocation();
  const targetY = viewRect.top + view.clientHeight * at;
  let bestEl: HTMLElement | null = null;
  let bestDist = Infinity;
  for (const section of sectionEls) {
    if (!section.dataset.filled) continue;
    const secRect = section.getBoundingClientRect();
    if (secRect.bottom <= viewRect.top || secRect.top >= viewRect.bottom) continue;
    for (const element of section.querySelectorAll<HTMLElement>(
      ".flow-block:not(.flow-block--separator)",
    )) {
      const children = element.querySelectorAll<HTMLElement>(".book-source, .book-image");
      const first = (children[0] ?? element).getBoundingClientRect();
      const last = (children[children.length - 1] ?? element).getBoundingClientRect();
      if (last.bottom <= viewRect.top || first.top >= viewRect.bottom) continue;
      const mid = (first.top + last.bottom) / 2;
      const dist = Math.abs(mid - targetY);
      if (dist < bestDist) {
        bestDist = dist;
        bestEl = element;
      }
    }
  }
  if (!bestEl) return currentLocation();
  return {
    blockId: bestEl.dataset.blockId ?? null,
    sentenceId: null,
    offset: 0,
  };
}

function report() {
  reportTimer = null;
  const view = viewport.value;
  if (!view || !sections.length) return;
  const location = currentLocation();
  if (!location) return;
  lastLocation = location;
  const ratio = props.paged
    ? (currentSection + (page.value + 1) / pageCount.value) / sections.length
    : view.scrollTop / Math.max(1, view.scrollHeight - view.clientHeight);
  emit("position", location, Math.min(1, Math.max(0, ratio)));
}

function scheduleReport() {
  if (reportTimer) clearTimeout(reportTimer);
  reportTimer = setTimeout(report, 150);
}

// ---- Building ----

/** Where the reading anchor currently sits, as a fraction of the viewport height. */
function anchorFraction(): number {
  const view = viewport.value;
  const element = !props.paged && sections.length ? firstVisibleSentence() : null;
  if (!view || !element) return 0.3;
  const offset = element.getBoundingClientRect().top - view.getBoundingClientRect().top;
  return Math.min(0.9, Math.max(0, offset / view.clientHeight));
}

function rebuild(target: FlowTarget | null = lastLocation) {
  if (!content.value) return;
  const at = anchorFraction();
  notes = numberedNotes(props.blocks).filter((note) => note.text.length > 0);
  sentences = new Map(
    props.blocks.flatMap((block) => block.sentences.map((sentence) => [sentence.id, sentence])),
  );
  sections = splitSections(
    props.blocks,
    props.bilingual,
    props.paged ? PAGED_BUDGET : SCROLL_BUDGET,
  );
  measuredChars = 0;
  measuredPixels = 0;
  currentSection = -1;
  openNote.value = null;
  if (props.paged) {
    observer?.disconnect();
    sectionEls = [];
    content.value.replaceChildren();
  } else buildScroll();
  jumpTo(target ?? "start", at);
}

/** Typography or size changed: content reflows natively; only geometry needs refreshing. */
function relayout() {
  if (!content.value || !sections.length) return;
  if (props.focusMode && props.activeFocus) {
    if (props.paged) measurePages();
    else reestimate();
    centerFocus(props.activeFocus, true);
    return;
  }
  const at = anchorFraction();
  if (props.paged) measurePages();
  else reestimate();
  if (lastLocation) jumpTo(lastLocation, at);
}

// ---- Interaction ----

function turnPage(direction: number) {
  const view = viewport.value;
  if (!view) return;
  if (props.paged) {
    const next = page.value + direction;
    if (next >= 0 && next < pageCount.value) page.value = next;
    else if (sections[currentSection + direction]) {
      showSection(currentSection + direction);
      if (direction < 0) page.value = pageCount.value - 1;
    } else emit("boundary", direction);
    scheduleReport();
    return;
  }
  const atEnd =
    direction > 0
      ? view.scrollTop + view.clientHeight >= view.scrollHeight - 2
      : view.scrollTop <= 0;
  if (atEnd) emit("boundary", direction);
  else {
    const line = Number.parseFloat(getComputedStyle(content.value!).lineHeight) || 32;
    view.scrollBy({ top: direction * (view.clientHeight - line * 2), behavior: "smooth" });
  }
}

function onWheel(event: WheelEvent) {
  clearProgrammaticScroll();
  if (!props.paged || wheelLocked || Math.abs(event.deltaY) < 4) return;
  event.preventDefault();
  wheelLocked = true;
  setTimeout(() => (wheelLocked = false), 280);
  turnPage(Math.sign(event.deltaY));
}

function onClick(event: MouseEvent) {
  const target = event.target as HTMLElement;
  const marker = target.closest<HTMLElement>("[data-note-id]");
  if (marker) {
    const note = notes.find((item) => item.id === marker.dataset.noteId);
    openNote.value =
      note && openNote.value?.note.id !== note.id
        ? { note, rect: marker.getBoundingClientRect() }
        : null;
    return;
  }
  // A drag selection ends with a click; leave it alone. An image-only selection has no text.
  const selection = window.getSelection();
  if (selection?.toString() || selectedSourceRanges(content.value!, selection).length) return;
  const tokenNode = target.closest<HTMLElement>("[data-token-start]");
  const sentenceEl = target.closest<HTMLElement>("[data-sentence-id]");
  const sentence = sentences.get(sentenceEl?.dataset.sentenceId ?? "");
  const token =
    sentence &&
    tokenNode &&
    sentence.tokens.find((item) => item.s === Number(tokenNode.dataset.tokenStart));
  if (token && tokenNode && sentence) {
    emit("ask-token", token, sentence, tokenNode.getBoundingClientRect());
    return;
  }
  if (props.focusMode) {
    const blockEl = target.closest<HTMLElement>("[data-block-id]");
    if (blockEl?.classList.contains("flow-block--separator")) return;
    const blockId = blockEl?.dataset.blockId;
    if (blockId) emit("focus-click", blockId, sentenceEl?.dataset.sentenceId ?? null);
    return;
  }
  if (sentence) emit("select-sentence", sentence);
}

function onPointerDown(event: PointerEvent) {
  clearProgrammaticScroll();
  if (!(event.target as HTMLElement).closest("[data-note-id]")) openNote.value = null;
}

/**
 * Copy the original text only: readings, note numbers and translations are decorations, and an
 * inline image contributes its stand-in text. Selections without source text copy natively.
 */
function onCopy(event: ClipboardEvent) {
  const ranges = selectedSourceRanges(content.value!, window.getSelection());
  const passage = ranges.length ? selectedPassage(props.blocks, ranges) : null;
  if (!passage || !event.clipboardData) return;
  event.clipboardData.setData("text/plain", passage.text);
  event.preventDefault();
}

function onContextMenu(event: MouseEvent) {
  const ranges = selectedSourceRanges(content.value!, window.getSelection());
  if (!ranges.length) return;
  event.preventDefault();
  emit("selection-menu", ranges, event.clientX, event.clientY);
}

function syncScrollFocus() {
  scrollFocusRaf = 0;
  if (props.paged || !props.activeFocus) return;
  if (performance.now() < suppressScrollUntil) return;
  const centered = centerLocation(0.4);
  if (centered?.blockId && centered.blockId !== props.activeFocus.blockId) {
    emit("scroll-focus", centered.blockId);
  }
}

function onScroll() {
  openNote.value = null;
  if (useMarginNote.value && activeTranslation.value) scheduleMarginSync();
  if (!props.paged && props.activeFocus && performance.now() >= suppressScrollUntil) {
    if (!scrollFocusRaf) scrollFocusRaf = requestAnimationFrame(syncScrollFocus);
  }
  scheduleReport();
}

function onScrollEnd() {
  clearProgrammaticScroll();
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") openNote.value = null;
}

const notePosition = computed<CSSProperties>(() => {
  const rect = openNote.value?.rect;
  if (!rect) return {};
  const width = Math.min(340, window.innerWidth - 24);
  const left = Math.max(12, Math.min(rect.left - 16, window.innerWidth - width - 12));
  return window.innerHeight - rect.bottom > 220
    ? { width: `${width}px`, left: `${left}px`, top: `${rect.bottom + 8}px` }
    : { width: `${width}px`, left: `${left}px`, bottom: `${window.innerHeight - rect.top + 8}px` };
});

/** Highlight via one generated rule instead of walking every rendered sentence. */
function updateHighlight() {
  if (!highlightStyle) return;
  const rules: string[] = [];
  if (props.focusMode && props.showFocus && props.activeFocus) {
    const blockSel = `.book-flow--focus .flow-block[data-block-id="${CSS.escape(props.activeFocus.blockId)}"]`;
    rules.push(`${blockSel}{position:relative}`);
    rules.push(
      `${blockSel}::before{content:"";position:absolute;left:-18px;top:calc(var(--flow-pad-top, 0px) + 0.35em);bottom:calc(var(--flow-pad-bottom, 0px) + 0.35em);width:2px;border-radius:2px;background:var(--r-accent);opacity:0.72}`,
    );
    if (props.activeFocus.sentenceId) {
      rules.push(
        `${blockSel} .book-sentence[data-sentence-id="${CSS.escape(props.activeFocus.sentenceId)}"]{background:var(--r-focus);border-radius:3px;box-decoration-break:clone}`,
      );
    }
  } else if (!props.focusMode && props.focusedSentenceId) {
    rules.push(
      `.book-flow .book-sentence[data-sentence-id="${CSS.escape(props.focusedSentenceId)}"]{background:var(--r-focus);border-radius:3px;box-decoration-break:clone}`,
    );
  }
  if (openNote.value)
    rules.push(
      `.book-flow [data-note-ranges*='"${CSS.escape(openNote.value.note.id)}"']{text-decoration:underline 2px var(--r-accent);text-underline-offset:.22em}`,
    );
  highlightStyle.textContent = rules.join("\n");
}

watch(
  () => props.focusMode,
  () => markProgrammaticScroll(false),
  { flush: "sync" },
);
watch(
  () => [props.blocks, props.bilingual, props.interlinear, props.paged],
  () => rebuild(),
);
watch(
  () => props.layoutKey,
  () => void nextTick(relayout),
);
watch(page, () => {
  openNote.value = null;
});
watch(
  [
    () => props.focusedSentenceId,
    () => props.focusMode,
    () => props.showFocus,
    () => props.activeFocus,
    openNote,
  ],
  updateHighlight,
  { deep: true },
);
watch(
  [() => props.showTranslation, () => props.activeFocus, useMarginNote],
  () => void nextTick(syncMarginPosition),
  { deep: true },
);
let noteObserver: ResizeObserver | null = null;
watch(marginNoteEl, (el) => {
  noteObserver?.disconnect();
  if (!el) return;
  noteObserver ??= new ResizeObserver(scheduleMarginSync);
  noteObserver.observe(el);
  scheduleMarginSync();
});

onMounted(() => {
  highlightStyle = document.createElement("style");
  document.head.append(highlightStyle);
  if (viewport.value) paneWidth.value = viewport.value.clientWidth;
  updateHighlight();
  rebuild(props.initialTarget ?? "start");
  void document.fonts.ready.then(() => {
    if (props.paged) relayout();
    syncMarginPosition();
  });
  resizeObserver = new ResizeObserver(() => {
    if (viewport.value) paneWidth.value = viewport.value.clientWidth;
    scheduleMarginSync();
    if (resizeTimer) clearTimeout(resizeTimer);
    resizeTimer = setTimeout(relayout, 120);
  });
  if (viewport.value) {
    resizeObserver.observe(viewport.value);
    viewport.value.addEventListener("scrollend", onScrollEnd);
  }
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  observer?.disconnect();
  resizeObserver?.disconnect();
  noteObserver?.disconnect();
  viewport.value?.removeEventListener("scrollend", onScrollEnd);
  highlightStyle?.remove();
  if (marginRaf) cancelAnimationFrame(marginRaf);
  if (scrollFocusRaf) cancelAnimationFrame(scrollFocusRaf);
  if (reportTimer) clearTimeout(reportTimer);
  if (resizeTimer) clearTimeout(resizeTimer);
  window.removeEventListener("keydown", onKeydown);
});

defineExpose({ jumpTo, turnPage, centerFocus, currentLocation, centerLocation });
</script>

<template>
  <section
    ref="rootEl"
    class="book-flow book-layout"
    :class="{
      'book-flow--paged': paged,
      'book-flow--focus': focusMode,
      'book-flow--focus-wide': useMarginNote,
    }"
  >
    <div
      ref="viewport"
      class="book-flow__viewport"
      @scroll.passive="onScroll"
      @wheel="onWheel"
      @pointerdown="onPointerDown"
    >
      <div ref="columnEl" class="book-flow__column">
        <div
          ref="content"
          class="book-flow__content"
          :style="
            paged ? { transform: `translateX(calc(${-page} * (100% + var(--flow-gap))))` } : {}
          "
          @click="onClick"
          @copy="onCopy"
          @contextmenu="onContextMenu"
        />
        <nav v-if="!paged && blocks.length" class="book-flow__chapter-nav" aria-label="章节">
          <button type="button" @click="emit('boundary', -1)">
            <ChevronLeft :size="15" />上一章
          </button>
          <button type="button" @click="emit('boundary', 1)">
            下一章<ChevronRight :size="15" />
          </button>
        </nav>
      </div>
    </div>

    <Transition name="margin-note">
      <aside
        v-if="useMarginNote && activeTranslation && marginBox"
        ref="marginNoteEl"
        class="focus-margin-note"
        :style="{
          top: `${marginBox.top}px`,
          left: `${marginBox.left}px`,
          width: `${marginBox.width}px`,
        }"
        aria-live="polite"
        aria-label="当前译文"
      >
        <slot name="note" :translation="activeTranslation">
          <FocusNoteBody :translation="activeTranslation" />
        </slot>
      </aside>
    </Transition>

    <Transition name="bottom-note">
      <aside
        v-if="focusMode && !useMarginNote && activeTranslation"
        class="focus-bottom-note"
        aria-live="polite"
        aria-label="当前译文"
      >
        <div class="focus-bottom-note__inner">
          <slot name="note" :translation="activeTranslation">
            <FocusNoteBody :translation="activeTranslation" />
          </slot>
        </div>
      </aside>
    </Transition>

    <footer v-if="paged" class="book-flow__pager">
      <button type="button" aria-label="上一页" @click="turnPage(-1)">
        <ChevronLeft :size="18" />
      </button>
      <button type="button" aria-label="下一页" @click="turnPage(1)">
        <ChevronRight :size="18" />
      </button>
    </footer>
    <aside
      v-if="openNote"
      class="book-flow__note"
      :style="notePosition"
      role="dialog"
      :aria-label="`注释 ${openNote.note.number}`"
    >
      <strong>注 {{ openNote.note.number }}</strong>
      <p>{{ openNote.note.text }}</p>
    </aside>
  </section>
</template>

<style scoped>
.book-flow {
  --flow-gap: 64px;
  --flow-line: calc(var(--reader-font-size, 24px) * var(--reader-line-height, 1.75));
  position: relative;
  height: 100%;
  display: flex;
  flex-direction: column;
}
.book-flow__viewport {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-anchor: auto;
  padding: 0 24px;
}
.book-flow__column {
  width: min(100%, var(--reader-content-width, 660px));
  margin: 0 auto;
  padding: 40px 0 24px;
}
.book-flow--focus:not(.book-flow--paged) .book-flow__column {
  padding: 34vh 0 46vh;
}
.book-flow--focus.book-flow--focus-wide .book-flow__column {
  /* Always reserve >= 320px on the right for the frameless margin translation note. */
  --flow-reserve-right: 320px;
  --flow-col-w: min(
    var(--reader-content-width, 660px),
    calc(100% - var(--flow-reserve-right) - 24px)
  );
  width: var(--flow-col-w);
  margin: 0 0 0
    clamp(
      20px,
      calc((100% - var(--flow-col-w)) * 0.38),
      calc(100% - var(--flow-col-w) - var(--flow-reserve-right))
    );
}
.book-flow__content :deep(.flow-block) {
  --flow-pad-top: var(--reader-para-gap, 22px);
  --flow-pad-bottom: 0px;
  padding-top: var(--reader-para-gap, 22px);
}
.book-flow__content :deep(.flow-block--literal) {
  --flow-pad-top: 0px;
  padding-top: 0;
}
.book-flow__content :deep(.flow-block:first-child) {
  --flow-pad-top: 0px;
  padding-top: 0;
}
.book-flow__content :deep(.flow-block--heading .book-source) {
  font-size: 1.25em;
  font-weight: 650;
  line-height: 1.5;
}
/* Author layout (spec 2.3). Indents apply to source and translation alike; size and font
   belong to the source text only. Values arrive as clamped CSS variables. */
.book-flow__content :deep(.flow-block) {
  padding-inline-start: var(--block-start-indent, 0);
  padding-inline-end: var(--block-end-indent, 0);
}
.book-flow__content :deep(.flow-block--text-indent .book-source:first-of-type),
.book-flow__content :deep(.flow-block--text-indent .book-translation--first) {
  text-indent: var(--block-text-indent, 0);
}
.book-flow__content :deep(.flow-block--scaled .book-source) {
  font-size: calc(var(--block-scale, 1) * 1em);
}
.book-flow__content :deep(.flow-block--heading.flow-block--scaled .book-source) {
  font-size: calc(var(--block-scale, 1) * 1.25em);
}
.book-flow__content :deep(.flow-block--font-gothic .book-source) {
  font-family: var(--font-book-gothic);
}
.book-flow__content :deep(.flow-block--font-mono .book-source) {
  font-family: var(--font-book-mono);
}
.book-flow__content :deep(.flow-block--no-wrap) {
  overflow-x: auto;
}
.book-flow__content :deep(.flow-block--no-wrap .book-source) {
  white-space: pre;
  overflow-wrap: normal;
}
.book-flow__content :deep(.book-separator) {
  width: 30%;
  margin: 0 auto;
  border: 0;
  border-top: 1px solid var(--r-border);
}
.book-flow__content :deep(.flow-block--heading) {
  --flow-pad-top: calc(var(--flow-line) * 1.5);
  --flow-pad-bottom: calc(var(--flow-line) * 0.5);
  padding-top: calc(var(--flow-line) * 1.5);
  padding-bottom: calc(var(--flow-line) * 0.5);
}
/*
 * Inline bilingual translation (used in translate preview): book serif face and
 * subtle left hairline keep it cohesive with the original text.
 */
.book-flow__content :deep(.book-translation) {
  font-family: var(--font-reader-zh);
  font-size: 0.88em;
  line-height: 1.75;
  color: var(--r-text-dim);
  letter-spacing: 0.015em;
  border-left: 2px solid color-mix(in srgb, var(--r-accent) 26%, transparent);
  padding-left: 0.8em;
}
/* Only the first translation line is set off from the source above it. */
.book-flow__content :deep(.book-source + .book-translation),
.book-flow__content :deep(.book-image img + .book-translation) {
  margin-top: 0.45em;
}
.book-flow__content :deep(.flow-block:has(.book-translation) + .flow-block) {
  padding-top: calc(var(--reader-para-gap, 22px) + 0.6em);
}
/* Sentence pairs: each translation hugs its sentence; a small gap closes the pair. */
.book-flow__content :deep(.flow-block--interlinear .book-translation--line) {
  margin: 0.15em 0 0.6em;
}
/* Frameless right margin note for wide focus reading. */
.focus-margin-note {
  position: absolute;
  z-index: 4;
  max-height: 58vh;
  overflow-y: auto;
  border-left: 1.5px solid color-mix(in srgb, var(--r-accent) 34%, transparent);
  padding: 2px 4px 2px 16px;
  color: var(--r-text-dim);
  font-family: var(--font-reader-zh);
  font-size: clamp(15px, calc(var(--reader-font-size, 24px) * 0.84), 20px);
  line-height: 1.78;
  letter-spacing: 0.015em;
  pointer-events: auto;
}
/* Narrow-screen / AI-open fallback: calm bottom subtitle strip. */
.focus-bottom-note {
  flex-shrink: 0;
  border-top: 1px solid var(--r-border);
  background: color-mix(in srgb, var(--r-bg) 94%, var(--r-panel-bg));
  padding: 14px 24px 18px;
  max-height: 32vh;
  overflow-y: auto;
}
.focus-bottom-note__inner {
  width: min(100%, var(--reader-content-width, 660px));
  margin: 0 auto;
  border-left: 2px solid color-mix(in srgb, var(--r-accent) 42%, transparent);
  padding-left: 14px;
  color: var(--r-text-dim);
  font-family: var(--font-reader-zh);
  font-size: clamp(15px, calc(var(--reader-font-size, 24px) * 0.84), 20px);
  line-height: 1.75;
  letter-spacing: 0.015em;
}
.margin-note-enter-active,
.margin-note-leave-active {
  transition:
    opacity 0.16s ease,
    transform 0.16s ease;
}
.margin-note-enter-from,
.margin-note-leave-to {
  opacity: 0;
  transform: translateX(6px);
}
.bottom-note-enter-active,
.bottom-note-leave-active {
  transition:
    opacity 0.16s ease,
    transform 0.16s ease;
}
.bottom-note-enter-from,
.bottom-note-leave-to {
  opacity: 0;
  transform: translateY(6px);
}
.book-flow__content :deep(.flow-block--break) {
  margin-top: calc(var(--flow-line) * 2);
}
.book-flow__content :deep(.flow-block--page) {
  min-height: 70vh;
  display: flex;
  flex-direction: column;
  justify-content: center;
  /* Top and bottom only: the block's own side indents still apply. */
  padding-top: var(--flow-line);
  padding-bottom: var(--flow-line);
}
.book-flow__content :deep(.book-image img) {
  max-height: 80vh;
  object-fit: contain;
}
.book-flow__chapter-nav {
  display: flex;
  justify-content: space-between;
  margin-top: calc(var(--flow-line) * 2);
  padding: 24px 0 40px;
  border-top: 1px solid var(--r-border);
}

/* Paged mode: fixed-height multicol; one column visible, translated by page. */
.book-flow--paged .book-flow__viewport {
  overflow: hidden;
  display: flex;
  justify-content: center;
}
.book-flow--paged .book-flow__column {
  height: 100%;
  padding: 32px 0 8px;
  overflow: hidden;
}
.book-flow--paged .book-flow__content {
  height: 100%;
  column-count: 1;
  column-gap: var(--flow-gap);
  column-fill: auto;
  transition: transform 0.18s ease-out;
}
.book-flow--paged .book-flow__content :deep(.flow-block) {
  break-inside: auto;
}
.book-flow--paged .book-flow__content :deep(.flow-block--heading) {
  break-after: avoid;
}
.book-flow--paged .book-flow__content :deep(.flow-block--break) {
  margin-top: 0;
  break-before: column;
}
.book-flow--paged .book-flow__content :deep(.flow-block--page) {
  min-height: 0;
  height: 100%;
  break-before: column;
  break-after: column;
}
.book-flow--paged .book-flow__content :deep(.book-image img) {
  max-height: 60vh;
}
.book-flow__pager {
  display: flex;
  justify-content: center;
  gap: 24px;
  padding: 6px 0 12px;
}

.book-flow__chapter-nav button,
.book-flow__pager button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 6px 12px;
  color: var(--r-text-dim);
  background: transparent;
  font: 13px var(--font-ui);
  cursor: pointer;
  transition:
    color var(--transition-base),
    border-color var(--transition-base);
}
.book-flow__chapter-nav button:hover,
.book-flow__pager button:hover {
  color: var(--r-accent);
  border-color: var(--r-accent);
}

.book-flow__note {
  position: fixed;
  z-index: var(--z-popover);
  max-height: 50vh;
  overflow: auto;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-md);
  padding: 12px 16px;
  color: var(--r-text);
  background: var(--r-panel-bg);
  box-shadow: var(--shadow-lg);
  font: 14px/1.8 var(--font-ui);
}
.book-flow__note strong {
  color: var(--r-accent);
  font-size: 12px;
}
.book-flow__note p {
  margin: 4px 0 0;
  white-space: pre-wrap;
}

@media (prefers-reduced-motion: reduce) {
  .book-flow--paged .book-flow__content {
    transition: none;
  }
}
</style>
