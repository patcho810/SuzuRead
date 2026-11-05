<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NDropdown, useMessage } from "naive-ui";
import type { Chapter, Sentence } from "../../../types/srpkg";
import type { TextRange } from "../../../types/layout";
import type { ContentEdit } from "../model/contentEdits";
import BookPages from "../../book-layout/components/BookPages.vue";
import ContentInspector from "./ContentInspector.vue";
import AnnotationEditor, { type AnnotationDraft } from "./AnnotationEditor.vue";

const props = defineProps<{
  chapter: Chapter;
  layoutKey: string;
  assetUrl: (path: string) => string;
  applyEdit: (edit: ContentEdit) => void;
  initialSelection?: { blockId: string; sentenceId: string | null } | null;
}>();
const emit = defineEmits<{
  (event: "select-sentence", selection: { blockId: string; sentenceId: string | null }): void;
}>();
const message = useMessage();
const pages = ref<InstanceType<typeof BookPages> | null>(null);
const inspector = ref<InstanceType<typeof ContentInspector> | null>(null);
const selectedBlockId = ref<string | null>(props.initialSelection?.blockId ?? null);
const selectedSentenceId = ref<string | null>(props.initialSelection?.sentenceId ?? null);
const bilingual = ref(true);
const annotation = ref<AnnotationDraft | null>(null);
const menu = ref<{ ranges: TextRange[]; x: number; y: number } | null>(null);
const blockIndex = computed(() =>
  props.chapter.blocks.findIndex((block) => block.id === selectedBlockId.value),
);
const block = computed(() => props.chapter.blocks[blockIndex.value] ?? null);
const sentence = computed(
  () => block.value?.sentences.find((item) => item.id === selectedSentenceId.value) ?? null,
);
const menuOptions = computed(() => [
  { key: "note", label: "添加注释" },
  { key: "heading", label: "设为标题段落" },
  { key: "ruby", label: "添加特殊注音", disabled: menu.value?.ranges.length !== 1 },
]);

watch(
  () => props.chapter.chapter_id,
  () => {
    selectedBlockId.value = null;
    selectedSentenceId.value = null;
    annotation.value = null;
    menu.value = null;
  },
);
watch(
  () => props.chapter,
  () => {
    if (!block.value) selectedBlockId.value = props.chapter.blocks[0]?.id ?? null;
    if (!sentence.value) selectedSentenceId.value = block.value?.sentences[0]?.id ?? null;
  },
  { immediate: true },
);
watch(
  () => [selectedBlockId.value, selectedSentenceId.value],
  () => {
    if (selectedBlockId.value)
      emit("select-sentence", {
        blockId: selectedBlockId.value,
        sentenceId: selectedSentenceId.value,
      });
  },
  { immediate: true },
);

function selectSentence(item: Sentence) {
  if (!canLeave()) return;
  selectedBlockId.value =
    props.chapter.blocks.find((block) =>
      block.sentences.some((sentence) => sentence.id === item.id),
    )?.id ?? null;
  selectedSentenceId.value = item.id;
}
function navigate(blockId: string, sentenceId?: string) {
  if (!canLeave()) return;
  selectedBlockId.value = blockId;
  selectedSentenceId.value = sentenceId ?? block.value?.sentences[0]?.id ?? null;
  pages.value?.jumpTo({ blockId, sentenceId: selectedSentenceId.value, offset: 0 });
}
function apply(edit: ContentEdit) {
  if (edit.kind !== "text" && edit.kind !== "layout" && !canLeave()) return;
  try {
    props.applyEdit(edit);
    annotation.value = null;
  } catch (cause) {
    message.warning(cause instanceof Error ? cause.message : String(cause));
  }
}
function selectionMenu(ranges: TextRange[], x: number, y: number) {
  if (!canLeave()) return;
  const owner = props.chapter.blocks.find((block) =>
    block.sentences.some((sentence) => sentence.id === ranges[0]?.sentence_id),
  );
  if (
    !owner ||
    ranges.some((range) => !owner.sentences.some((sentence) => sentence.id === range.sentence_id))
  ) {
    message.info("请在同一段内选取注释范围；跨段内容可以分别添加注释。");
    return;
  }
  selectedBlockId.value = owner.id;
  selectedSentenceId.value = ranges[0].sentence_id;
  menu.value = { ranges, x, y };
}
function addAnnotation(kind: "note" | "ruby" | "heading") {
  if (!menu.value) return;
  if (kind === "heading" && block.value) {
    apply({ kind: "heading-selection", blockId: block.value.id, ranges: menu.value.ranges });
    menu.value = null;
    return;
  }
  if (kind === "heading") return;
  annotation.value = {
    kind,
    id: `${kind}-${crypto.randomUUID()}`,
    text: "",
    ranges: menu.value.ranges,
  };
  menu.value = null;
}

const hasPendingChanges = computed(() => Boolean(inspector.value?.hasPendingChanges));
function canLeave(): boolean {
  if (!hasPendingChanges.value) return true;
  message.warning("原文或排版还有未应用的修改，请先应用或还原修改。");
  return false;
}
defineExpose({ canLeave, hasPendingChanges });
</script>

<template>
  <div class="layout-workspace">
    <div class="layout-preview">
      <header>
        <span>分页预览</span><label><input v-model="bilingual" type="checkbox" />双语对照</label>
      </header>
      <BookPages
        :key="chapter.chapter_id"
        ref="pages"
        :blocks="chapter.blocks"
        :bilingual="bilingual"
        :layout-key="layoutKey"
        :asset-url="assetUrl"
        :initial-target="{ blockId: selectedBlockId, sentenceId: selectedSentenceId, offset: 0 }"
        :focused-sentence-id="selectedSentenceId"
        @select-sentence="selectSentence"
        @ask-token="(_token, sentence) => selectSentence(sentence)"
        @selection-menu="selectionMenu"
      />
    </div>
    <aside class="layout-inspector" aria-label="结构与排版编辑">
      <label
        >当前段落<select
          :value="selectedBlockId"
          @change="navigate(($event.target as HTMLSelectElement).value)"
        >
          <option v-for="(item, index) in chapter.blocks" :key="item.id" :value="item.id">
            {{ index + 1 }} ·
            {{ item.sentences[0]?.text.slice(0, 16) || item.image?.alt || "空段落" }}
          </option>
        </select></label
      >
      <ContentInspector
        v-if="block"
        ref="inspector"
        :block="block"
        :sentence="sentence"
        :previous-block-id="chapter.blocks[blockIndex - 1]?.id ?? null"
        @edit="apply"
        @annotation="annotation = $event"
        @select="navigate(block.id, $event)"
        @selection-menu="selectionMenu"
      />
      <button v-else @click="apply({ kind: 'insert-block', afterId: null })">添加正文段落</button>
    </aside>
    <NDropdown
      trigger="manual"
      :show="Boolean(menu)"
      :x="menu?.x ?? 0"
      :y="menu?.y ?? 0"
      :options="menuOptions"
      @select="addAnnotation"
      @clickoutside="menu = null"
    />
    <AnnotationEditor
      v-if="block"
      :block="block"
      :draft="annotation"
      @save="apply"
      @close="annotation = null"
    />
  </div>
</template>

<style scoped>
.layout-workspace {
  height: 100%;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) 300px;
}
.layout-preview {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}
.layout-preview header {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  padding: 8px 20px;
  font: 13px/1.5 var(--font-ui);
}
.layout-preview :deep(.book-pages) {
  flex: 1;
  height: auto;
}
.layout-inspector {
  padding: 16px;
  overflow: auto;
  border-left: 1px solid var(--r-border);
  font: 13px/1.6 var(--font-ui);
}
.layout-inspector > label {
  display: grid;
  gap: 6px;
  margin-bottom: 16px;
}
select,
button {
  font: inherit;
  color: inherit;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  padding: 6px;
  min-width: 0;
}
@media (max-width: 900px) {
  .layout-workspace {
    grid-template-columns: minmax(0, 1fr) 250px;
  }
}
@media (max-width: 650px) {
  .layout-workspace {
    display: block;
    overflow: auto;
  }
  .layout-preview {
    height: 65vh;
    min-height: 320px;
  }
  .layout-inspector {
    border-left: 0;
    border-top: 1px solid var(--r-border);
  }
}
</style>
