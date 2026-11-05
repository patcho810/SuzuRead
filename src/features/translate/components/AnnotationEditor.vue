<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NModal } from "naive-ui";
import type { TextRange } from "../../../types/layout";
import type { Block } from "../../../types/srpkg";
import type { ContentEdit } from "../model/contentEdits";

export interface AnnotationDraft {
  kind: "note" | "ruby";
  id: string;
  ranges: TextRange[];
  text: string;
  style?: "above" | "parentheses";
}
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
    style="width: min(560px, 90vw)"
    @close="emit('close')"
    @update:show="!$event && emit('close')"
  >
    <form class="annotation-form" @submit.prevent="save">
      <blockquote>{{ selectedText }}</blockquote>
      <label
        >内容<textarea
          v-model="text"
          rows="5"
          required
          :maxlength="draft?.kind === 'ruby' ? 1000 : undefined"
        />
      </label>
      <label v-if="draft?.kind === 'ruby'"
        >显示方式<select v-model="style">
          <option value="above">原文上方</option>
          <option value="parentheses">原文后括号</option>
        </select></label
      >
      <div>
        <button type="button" @click="emit('close')">取消</button
        ><button type="submit">应用</button>
      </div>
    </form>
  </NModal>
</template>

<style scoped>
.annotation-form {
  display: grid;
  gap: 16px;
}
blockquote {
  margin: 0;
  padding: 8px 12px;
  border-left: 3px solid currentColor;
  white-space: pre-wrap;
  max-height: 180px;
  overflow: auto;
}
label {
  display: grid;
  gap: 6px;
}
textarea,
select,
button {
  font: inherit;
  color: inherit;
  background: transparent;
  border: 1px solid currentColor;
  border-radius: 4px;
  padding: 8px;
}
textarea {
  resize: vertical;
}
button {
  margin-right: 8px;
  cursor: pointer;
}
</style>
