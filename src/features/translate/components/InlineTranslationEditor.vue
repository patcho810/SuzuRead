<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { NButton, NInput, NTag } from "naive-ui";
import type { Sentence } from "../../../types/srpkg";
import type { SentenceEditState } from "../../../types/editor";
import { defaultSentenceEditState } from "../../../types/editor";

const props = defineProps<{
  sentence: Sentence;
  state?: SentenceEditState;
}>();

const emit = defineEmits<{
  (e: "save", text: string): void;
  (e: "toggle-review", reviewNeeded: boolean): void;
}>();

const inputRef = ref<InstanceType<typeof NInput> | null>(null);
const draft = ref(props.sentence.translation?.text ?? "");

watch(
  () => props.sentence.id,
  () => {
    draft.value = props.sentence.translation?.text ?? "";
    void nextTick(() => inputRef.value?.focus());
  },
);

watch(
  () => props.sentence.translation?.text ?? "",
  (value) => {
    draft.value = value;
  },
);

function state() {
  return props.state ?? defaultSentenceEditState();
}

function commit() {
  const current = props.sentence.translation?.text ?? "";
  if (draft.value !== current) {
    emit("save", draft.value);
  }
}

function clearTranslation() {
  draft.value = "";
  commit();
}

defineExpose({ commit });
</script>

<template>
  <div class="inline-editor">
    <div class="inline-editor__head">
      <div class="inline-editor__meta">
        <span>{{ sentence.id }}</span>
        <NTag v-if="state().translated" size="tiny" type="success" :bordered="false">已译</NTag>
        <NTag v-if="state().translationStale" size="tiny" type="warning" :bordered="false">
          待复核
        </NTag>
        <NTag v-if="state().reviewNeeded" size="tiny" type="error" :bordered="false">
          人工复核
        </NTag>
      </div>
      <div class="inline-editor__actions">
        <NButton size="tiny" secondary @click="commit">保存译文</NButton>
        <NButton size="tiny" quaternary @click="clearTranslation">清空</NButton>
        <NButton
          size="tiny"
          quaternary
          :type="state().reviewNeeded ? 'warning' : 'default'"
          @click="emit('toggle-review', !state().reviewNeeded)"
        >
          {{ state().reviewNeeded ? "取消复核" : "标记复核" }}
        </NButton>
      </div>
    </div>

    <NInput
      ref="inputRef"
      v-model:value="draft"
      type="textarea"
      class="inline-editor__input"
      placeholder="输入这句的译文"
      :autosize="{ minRows: 2, maxRows: 6 }"
      @blur="commit"
      @keydown.ctrl.enter.prevent="commit"
      @keydown.meta.enter.prevent="commit"
    />
  </div>
</template>

<style scoped>
.inline-editor {
  margin-top: 12px;
  border: 1px solid color-mix(in srgb, var(--r-accent, #8577e8) 54%, transparent);
  border-radius: 10px;
  padding: 12px;
  background: color-mix(in srgb, var(--r-panel-bg, #181a19) 88%, var(--r-accent, #8577e8));
}

.inline-editor__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
}

.inline-editor__meta,
.inline-editor__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.inline-editor__meta span {
  color: var(--r-text-faint, #8f8c84);
  font-family: ui-monospace, monospace;
  font-size: 11px;
}

.inline-editor__input :deep(textarea) {
  font-size: 15px;
  line-height: 1.7;
  color: var(--r-text, #f3f1ea);
}

@media (max-width: 720px) {
  .inline-editor__head {
    align-items: stretch;
    flex-direction: column;
  }
}
</style>
