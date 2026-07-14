<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from "vue";
import type { Chapter, Sentence } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import InlineTranslationEditor from "./InlineTranslationEditor.vue";

const props = defineProps<{
  chapter: Chapter;
  editor: EditorState;
}>();

const emit = defineEmits<{
  (e: "save-translation", blockId: string, sentenceId: string, text: string): void;
  (e: "toggle-sentence-review", blockId: string, sentenceId: string, reviewNeeded: boolean): void;
}>();

const selected = ref<{ blockId: string; sentenceId: string } | null>(null);
const inlineEditor = shallowRef<{ commit: () => void } | null>(null);

const textBlocks = computed(() => props.chapter.blocks.filter((block) => block.type !== "image"));

function firstSentence() {
  for (const block of textBlocks.value) {
    const sentence = block.sentences[0];
    if (sentence) return { blockId: block.id, sentenceId: sentence.id };
  }
  return null;
}

watch(
  () => props.chapter.chapter_id,
  () => {
    selected.value = firstSentence();
  },
  { immediate: true },
);

function isSelected(blockId: string, sentenceId: string) {
  return selected.value?.blockId === blockId && selected.value?.sentenceId === sentenceId;
}

function sentenceState(sentenceId: string) {
  return props.editor.sentences[sentenceId];
}

function commitActive() {
  inlineEditor.value?.commit();
}

function bindInlineEditor(el: unknown) {
  inlineEditor.value = (el as { commit: () => void } | null) ?? null;
}

async function selectSentence(blockId: string, sentenceId: string) {
  commitActive();
  selected.value = { blockId, sentenceId };
  await nextTick();
}

function translationText(sentence: Sentence) {
  return sentence.translation?.text.trim() ?? "";
}

defineExpose({ commitActive, selectSentence });
</script>

<template>
  <div class="translation-canvas">
    <section
      v-for="block in chapter.blocks"
      :key="block.id"
      class="tc-block"
      :class="`tc-block--${block.type}`"
      :data-block-id="block.id"
    >
      <template v-if="block.type === 'image'">
        <div class="tc-image">
          <span>{{ block.image?.alt ?? block.image?.src ?? "包内图片" }}</span>
        </div>
      </template>

      <template v-else>
        <div class="tc-block__sentences">
          <div
            v-for="sentence in block.sentences"
            :key="sentence.id"
            class="tc-sentence-wrap"
            :data-sentence-id="sentence.id"
          >
            <span class="tc-gutter" :title="sentence.id">{{ sentence.id }}</span>
            <button
              type="button"
              class="tc-sentence"
              :class="{ 'tc-sentence--active': isSelected(block.id, sentence.id) }"
              @click="selectSentence(block.id, sentence.id)"
            >
              <span class="tc-sentence__text">{{ sentence.text || "空句" }}</span>
              <span v-if="translationText(sentence)" class="tc-sentence__translation">
                {{ translationText(sentence) }}
              </span>
            </button>

            <InlineTranslationEditor
              v-if="isSelected(block.id, sentence.id)"
              :ref="bindInlineEditor"
              :sentence="sentence"
              :state="sentenceState(sentence.id)"
              @save="(text) => emit('save-translation', block.id, sentence.id, text)"
              @toggle-review="(review) => emit('toggle-sentence-review', block.id, sentence.id, review)"
            />
          </div>
        </div>
      </template>
    </section>
  </div>
</template>

<style scoped>
/* 正文列对齐阅读页 .reader-pane__inner：居中、760px 上限、左右留白用排版变量。
   --reader-* 由父层（TranslateView 的正文容器）绑定，此处只消费。 */
.translation-canvas {
  width: min(760px, 100%);
  margin: 0 auto;
  padding: 34px var(--reader-page-padding, 24px) 80px;
}

/* 段落之间不再有分界线：块间距用排版段距变量（对齐阅读页 ChapterContent 的 .blocks gap）。 */
.tc-block {
  margin-bottom: var(--reader-para-gap, 22px);
}

.tc-block__sentences {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

/* 每句一行：左侧句 id gutter + 右侧句内容（含选中时的内联编辑器）。 */
.tc-sentence-wrap {
  display: grid;
  grid-template-columns: 8.5em 1fr;
  align-items: baseline;
  column-gap: 8px;
  scroll-margin: 120px;
}

/* id gutter：弱色等宽字体、左对齐、单行省略号，纯展示不可点（真锚点在 data-sentence-id）。
   左对齐 + 尾部省略：id 前缀（章-块-句）比尾部更可辨，宁可截尾。 */
.tc-gutter {
  color: var(--r-text-faint, #8f8c84);
  font-family: ui-monospace, "SFMono-Regular", Menlo, Consolas, monospace;
  font-size: 11px;
  text-align: left;
  user-select: text;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding-top: 0.6em;
}

/* 选中态的内联编辑器落在第二列（跨过 gutter）。 */
.tc-sentence-wrap > :deep(.inline-editor) {
  grid-column: 2;
}

.tc-sentence {
  width: 100%;
  border: 1px solid transparent;
  border-radius: 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 6px 12px;
  color: var(--r-text, #f3f1ea);
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.tc-sentence:hover {
  background: color-mix(in srgb, var(--r-panel-bg, #181a19) 74%, transparent);
}

/* 选中：圆角 + 半透明 tint 高亮（不加实色描边硬线，对齐阅读页做法）。 */
.tc-sentence--active {
  background: color-mix(in srgb, var(--r-panel-bg, #181a19) 82%, var(--r-accent, #8577e8));
}

/* 正文字号/行距/字距复用阅读页排版变量，与阅读页视觉一致。 */
.tc-sentence__text {
  font-size: var(--reader-font-size, 20px);
  font-weight: 650;
  line-height: var(--reader-line-height, 1.75);
  letter-spacing: var(--reader-letter-spacing, 0);
}

.tc-block--heading .tc-sentence__text {
  font-size: calc(var(--reader-font-size, 20px) * 1.25);
}

.tc-sentence__translation {
  color: var(--r-text-dim, #bebbb1);
  font-size: 15px;
  line-height: 1.65;
}

/* 图片占位：虚线是占位语义（非分区线），保留。 */
.tc-image {
  min-height: 180px;
  border: 1px dashed var(--r-border, #30332f);
  border-radius: 8px;
  display: grid;
  place-items: center;
  color: var(--r-text-faint, #8f8c84);
  background: var(--r-panel-bg, #181a19);
}

@media (max-width: 720px) {
  .tc-sentence-wrap {
    grid-template-columns: 6.5em 1fr;
    column-gap: 6px;
  }
}
</style>
