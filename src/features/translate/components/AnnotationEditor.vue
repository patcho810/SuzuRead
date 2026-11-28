<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NButton, NInput, NModal, NRadioButton, NRadioGroup } from "naive-ui";
import type { Block } from "../../../types/srpkg";
import type { ContentEdit } from "../model/contentEdits";
import type { AnnotationDraft } from "../model/sourceMenu";

const props = defineProps<{ block: Block; draft: AnnotationDraft | null }>();
const emit = defineEmits<{ (event: "save", edit: ContentEdit): void; (event: "close"): void }>();
const text = ref("");
const style = ref<"above" | "parentheses">("above");
watch(
  () => props.draft,
  (draft) => {
    text.value = draft?.text ?? "";
    style.value = draft?.style ?? "above";
  },
  { immediate: true },
);
const selectedText = computed(
  () =>
    props.draft?.ranges
      .map(
        (range) =>
          props.block.sentences
            .find((sentence) => sentence.id === range.sentence_id)
            ?.text.slice(range.start, range.end) ?? "",
      )
      .join("") ?? "",
);
function save() {
  const draft = props.draft;
  if (!draft || !text.value.trim()) return;
  if (draft.kind === "note") {
    emit("save", {
      kind: "note",
      blockId: props.block.id,
      id: draft.id,
      text: text.value,
      ranges: draft.ranges,
    });
  } else {
    const range = draft.ranges[0];
    emit("save", {
      kind: "ruby",
      blockId: props.block.id,
      sentenceId: range.sentence_id,
      ruby: {
        id: draft.id,
        start: range.start,
        end: range.end,
        text: text.value,
        style: style.value,
      },
    });
  }
}
</script>

<template>
  <NModal
    :show="Boolean(draft)"
    preset="card"
    :title="draft?.kind === 'note' ? '编辑注释' : '编辑特殊注音'"
    style="width: min(520px, 92vw)"
    @update:show="!$event && emit('close')"
  >
    <blockquote class="annotation-source">{{ selectedText }}</blockquote>

    <label class="annotation-label" for="annotation-text">
      {{ draft?.kind === "note" ? "注释内容" : "注音" }}
    </label>
    <NInput
      id="annotation-text"
      v-model:value="text"
      type="textarea"
      :autosize="draft?.kind === 'ruby' ? { minRows: 1, maxRows: 4 } : { minRows: 3, maxRows: 10 }"
      :maxlength="draft?.kind === 'ruby' ? 1000 : undefined"
      @keydown.ctrl.enter.prevent="save"
    />

    <template v-if="draft?.kind === 'ruby'">
      <label class="annotation-label">显示方式</label>
      <NRadioGroup v-model:value="style" size="small">
        <NRadioButton value="above">原文上方</NRadioButton>
        <NRadioButton value="parentheses">原文后括号</NRadioButton>
      </NRadioGroup>
    </template>

    <template #action>
      <div class="actions">
        <NButton @click="emit('close')">取消</NButton>
        <NButton type="primary" :disabled="!text.trim()" @click="save">应用</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.annotation-source {
  max-height: 140px;
  margin: 0;
  overflow: auto;
  border-left: 3px solid var(--accent);
  border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  padding: 8px 12px;
  color: var(--text);
  background: var(--surface-muted);
  font-family: var(--font-reader);
  font-size: 15px;
  line-height: 1.7;
  white-space: pre-wrap;
}
.annotation-label {
  display: block;
  margin: 14px 0 6px;
  color: var(--text-muted);
  font-size: 13px;
}
.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
