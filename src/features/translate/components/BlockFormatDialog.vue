<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NButton, NModal, NRadioButton, NRadioGroup, NSelect } from "naive-ui";
import type { Block } from "../../../types/srpkg";
import type { BlockLayout } from "../../../types/layout";
import { applyFormatChoice, formatChoice, type FormatChoice } from "../model/blockFormat";

const props = defineProps<{ block: Block | null }>();
const emit = defineEmits<{ (e: "save", layout: BlockLayout | null): void; (e: "close"): void }>();

const draft = ref<FormatChoice>(formatChoice(null));

watch(
  () => props.block,
  (block) => (draft.value = formatChoice(block?.layout)),
  { immediate: true },
);

const headingOptions = [
  { label: "默认", value: 0 },
  ...[1, 2, 3, 4, 5, 6].map((level) => ({ label: `${level} 级`, value: level })),
];
const headingLevel = computed({
  get: () => draft.value.headingLevel ?? 0,
  set: (value: number) => (draft.value.headingLevel = value || null),
});

function save() {
  emit("save", applyFormatChoice(props.block?.layout, draft.value));
}
</script>

<template>
  <NModal
    :show="block !== null"
    preset="card"
    title="段落格式"
    style="width: min(440px, 92vw)"
    @update:show="!$event && emit('close')"
  >
    <div class="format-form">
      <label>对齐</label>
      <NRadioGroup v-model:value="draft.align" size="small">
        <NRadioButton value="start">左对齐</NRadioButton>
        <NRadioButton value="center">居中</NRadioButton>
        <NRadioButton value="end">右对齐</NRadioButton>
      </NRadioGroup>

      <label>分页</label>
      <NRadioGroup v-model:value="draft.breaks" size="small">
        <NRadioButton value="none">无</NRadioButton>
        <NRadioButton value="before">前面分页</NRadioButton>
        <NRadioButton value="after">后面分页</NRadioButton>
        <NRadioButton value="alone">单独成页</NRadioButton>
      </NRadioGroup>

      <template v-if="block?.type === 'heading'">
        <label>标题级别</label>
        <NSelect v-model:value="headingLevel" size="small" :options="headingOptions" />
      </template>
    </div>
    <template #action>
      <div class="actions">
        <NButton @click="emit('close')">取消</NButton>
        <NButton type="primary" @click="save">应用</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.format-form {
  display: grid;
  grid-template-columns: auto 1fr;
  align-items: center;
  gap: 14px 16px;
}
.format-form label {
  color: var(--text-muted);
  font-size: 13px;
}
.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
