<script setup lang="ts">
import { computed, reactive, ref, watch, nextTick, onMounted } from "vue";
import { AlertTriangle, Check } from "@lucide/vue";
import type { Chapter, Sentence } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { buildTranslationRows } from "../model/translationRows";
import AuthoredSentence from "../../book-layout/components/AuthoredSentence.vue";

const props = defineProps<{
  chapter: Chapter;
  editor: EditorState;
  sourceLang?: string;
  targetLang?: string;
  initialSelection?: { blockId: string; sentenceId: string | null } | null;
}>();
const languageName = (lang?: string) =>
  ({ ja: "日语", en: "英语", zh: "中文" })[
    lang?.toLowerCase().split(/[-_]/)[0] as "ja" | "en" | "zh"
  ] ??
  lang ??
  "";
const emit = defineEmits<{
  (e: "save-translation", blockId: string, sentenceId: string, text: string): void;
  (e: "toggle-sentence-review", blockId: string, sentenceId: string, reviewNeeded: boolean): void;
  (e: "confirm-translation", blockId: string, sentenceId: string): void;
  /** 选中行变化（含切章后默认选中首句），供 AI 面板取当前句。 */
  (e: "select-sentence", selection: { blockId: string; sentenceId: string } | null): void;
}>();

const drafts = reactive<Record<string, string>>({});
const root = ref<HTMLElement | null>(null);
const selected = ref<{ blockId: string; sentenceId: string } | null>(null);
const sentences = computed(() => buildTranslationRows(props.chapter));

function resetDrafts() {
  for (const key of Object.keys(drafts)) delete drafts[key];
  for (const { sentence } of sentences.value)
    drafts[sentence.id] = sentence.translation?.text ?? "";
  const initial = props.initialSelection;
  const first =
    sentences.value.find(
      (item) => item.blockId === initial?.blockId && item.sentence.id === initial?.sentenceId,
    ) ?? sentences.value[0];
  selected.value = first ? { blockId: first.blockId, sentenceId: first.sentence.id } : null;
  void nextTick(scrollToSelection);
}

function scrollToSelection() {
  if (selected.value)
    root.value
      ?.querySelector(`[data-sentence-id="${CSS.escape(selected.value.sentenceId)}"]`)
      ?.scrollIntoView({ block: "center" });
}
onMounted(scrollToSelection);

watch(() => props.chapter.chapter_id, resetDrafts, { immediate: true });
// The parent only changes persisted translations through edits/undo/AI application.
// Reconcile those values without discarding drafts on unrelated glossary changes.
watch(
  () =>
    sentences.value.map(({ sentence }) => [sentence.id, sentence.translation?.text ?? ""] as const),
  (next, old) => {
    const previous = new Map(old);
    for (const [id, text] of next) if (previous.get(id) !== text) drafts[id] = text;
    const remaining = new Set(next.map(([id]) => id));
    for (const id of Object.keys(drafts)) if (!remaining.has(id)) delete drafts[id];

    // Structural edits may move or remove the selected sentence.
    const current =
      sentences.value.find((item) => item.sentence.id === selected.value?.sentenceId) ??
      sentences.value[0];
    if (
      current?.blockId !== selected.value?.blockId ||
      current?.sentence.id !== selected.value?.sentenceId
    ) {
      selected.value = current
        ? { blockId: current.blockId, sentenceId: current.sentence.id }
        : null;
    }
  },
);
watch(selected, (value) => emit("select-sentence", value), { immediate: true });

function sentenceState(sentenceId: string) {
  return props.editor.sentences[sentenceId];
}

function commit(blockId: string, sentence: Sentence) {
  const next = drafts[sentence.id] ?? "";
  if (next !== (sentence.translation?.text ?? ""))
    emit("save-translation", blockId, sentence.id, next);
}

function commitActive() {
  const current = selected.value;
  if (!current) return;
  const found = sentences.value.find(
    (item) => item.blockId === current.blockId && item.sentence.id === current.sentenceId,
  );
  if (found) commit(found.blockId, found.sentence);
}

function selectSentence(blockId: string, sentenceId: string) {
  if (selected.value?.sentenceId !== sentenceId) commitActive();
  selected.value = { blockId, sentenceId };
}

defineExpose({ commitActive, selectSentence });
</script>

<template>
  <div ref="root" class="translation-canvas">
    <header class="canvas-head">
      <span>{{ languageName(sourceLang) }}原文</span>
      <span>{{ languageName(targetLang) }}译文</span>
    </header>

    <section
      v-for="block in chapter.blocks"
      :key="block.id"
      class="tc-block"
      :data-block-id="block.id"
    >
      <div v-if="block.type === 'image'" class="tc-image">
        <span>{{ block.image?.alt ?? block.image?.src ?? "包内图片" }}</span>
      </div>

      <div
        v-for="sentence in block.sentences"
        v-else
        :key="sentence.id"
        class="sentence-row"
        :class="[
          `sentence-row--${block.type}`,
          { 'sentence-row--active': selected?.sentenceId === sentence.id },
        ]"
        :data-sentence-id="sentence.id"
      >
        <div class="source-cell" @click="selectSentence(block.id, sentence.id)">
          <span class="sentence-id">{{ sentence.id }}</span>
          <AuthoredSentence v-if="sentence.text" :sentence="sentence" />
          <p v-else>空句</p>
        </div>

        <div class="target-cell">
          <textarea
            v-model="drafts[sentence.id]"
            rows="2"
            spellcheck="false"
            :aria-label="`译文 ${sentence.id}`"
            placeholder="输入对应译文"
            @focus="selectSentence(block.id, sentence.id)"
            @blur="commit(block.id, sentence)"
            @keydown.ctrl.enter.prevent="commit(block.id, sentence)"
            @keydown.meta.enter.prevent="commit(block.id, sentence)"
          />
          <div class="row-status">
            <span v-if="!sentence.translation?.text.trim()">未译</span>
            <span
              v-else-if="
                sentenceState(sentence.id)?.translated &&
                !sentenceState(sentence.id)?.translationStale &&
                !sentenceState(sentence.id)?.reviewNeeded
              "
              ><Check :size="12" />已确认</span
            >
            <button
              v-else
              type="button"
              @click="
                commit(block.id, sentence);
                emit('confirm-translation', block.id, sentence.id);
              "
            >
              待复核 · 确认译文
            </button>
            <small v-if="sentence.translation"
              >{{ sentenceState(sentence.id)?.translationImported ? "包内译文 · " : ""
              }}{{
                sentence.translation.translator === "ai"
                  ? "AI 生成"
                  : sentence.translation.translator === "mt"
                    ? "机器翻译"
                    : "人工译文"
              }}</small
            >
            <button
              v-if="
                sentenceState(sentence.id)?.translationStale ||
                sentenceState(sentence.id)?.reviewNeeded
              "
              type="button"
              :class="{ active: sentenceState(sentence.id)?.reviewNeeded }"
              @click="
                emit(
                  'toggle-sentence-review',
                  block.id,
                  sentence.id,
                  !sentenceState(sentence.id)?.reviewNeeded,
                )
              "
            >
              <AlertTriangle :size="12" />{{
                sentenceState(sentence.id)?.reviewNeeded ? "待人工复核" : "译文已变化"
              }}
            </button>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.translation-canvas {
  width: 100%;
  min-width: 0;
}

.canvas-head {
  position: sticky;
  z-index: 2;
  top: 0;
  height: 42px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  border-bottom: 1px solid var(--r-border);
  color: var(--r-text-dim);
  background: var(--r-bar-bg);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  font: 11px var(--font-label);
  font-weight: 600;
  letter-spacing: 0.06em;
}

.canvas-head span {
  display: flex;
  align-items: center;
  padding: 0 24px;
}

.canvas-head span + span {
  border-left: 1px solid var(--r-border);
}

.sentence-row {
  min-width: 0;
  min-height: 110px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  border-bottom: 1px solid var(--r-border);
  scroll-margin: 90px;
  transition: background var(--transition-base);
}

.sentence-row--active {
  background: var(--r-highlight);
  box-shadow: inset 3px 0 0 var(--r-accent);
}

.source-cell,
.target-cell {
  min-width: 0;
  padding: 18px 24px;
}

.source-cell {
  cursor: text;
}

.target-cell {
  border-left: 1px solid var(--r-border);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
}

.sentence-id {
  display: block;
  margin-bottom: 6px;
  color: var(--r-text-faint);
  font: 10px var(--font-label);
  font-weight: 600;
}

.source-cell p {
  margin: 0;
  color: var(--r-text);
  font-family: var(--font-reader);
  font-size: 16.5px;
  font-weight: 500;
  line-height: 1.8;
}
rt {
  font-size: 0.6em;
  color: var(--r-text-dim);
}

.sentence-row--heading .source-cell p {
  font-size: 19px;
  font-weight: 700;
}

.target-cell textarea {
  width: 100%;
  min-height: 56px;
  resize: vertical;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  padding: 8px 10px;
  color: var(--r-text);
  background: transparent;
  font-family: var(--font-ui);
  font-size: 15px;
  line-height: 1.7;
  transition: all var(--transition-base);
}

.target-cell textarea:hover {
  border-color: var(--r-border);
  background: var(--r-input-bg);
}

.target-cell textarea:focus {
  border-color: var(--r-accent);
  outline: none;
  background: var(--r-input-bg);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--r-accent) 15%, transparent);
}

.target-cell textarea::placeholder {
  color: var(--r-text-faint);
}

.row-status {
  min-height: 20px;
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
}

.row-status span,
.row-status button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  padding: 2px 6px;
  border-radius: var(--radius-xs);
  color: var(--r-text-faint);
  background: transparent;
  font-size: 10.5px;
  font-weight: 500;
}

.row-status span {
  color: var(--success);
  background: color-mix(in srgb, var(--success) 12%, transparent);
}

.row-status button {
  color: var(--r-accent);
  background: var(--r-chip-bg);
  cursor: pointer;
  transition: all var(--transition-base);
}

.row-status button.active {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.tc-image {
  min-height: 150px;
  display: grid;
  place-items: center;
  border-bottom: 1px solid var(--r-border);
  color: var(--r-text-faint);
  background: var(--r-panel-bg);
  font-size: 13px;
}

@media (max-width: 720px) {
  .source-cell,
  .target-cell {
    padding: 14px;
  }
  .source-cell p {
    font-size: 15px;
  }
  .target-cell textarea {
    font-size: 14px;
  }
}
</style>
