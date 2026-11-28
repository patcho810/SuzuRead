<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NButton, NModal, NRadioButton, NRadioGroup, NSelect } from "naive-ui";
import type { Block } from "../../../types/srpkg";
import { defaultBlockLayout, type BlockLayout } from "../../../types/layout";

const props = defineProps<{ block: Block | null }>();
const emit = defineEmits<{ (e: "save", layout: BlockLayout | null): void; (e: "close"): void }>();

type Breaks = "none" | "before" | "after" | "alone";
const draft = ref<BlockLayout>(defaultBlockLayout());
const breaks = ref<Breaks>("none");

watch(
  () => props.block,
  (block) => {
    const layout = { ...defaultBlockLayout(), ...block?.layout };
    draft.value = {
      align: layout.align,
      heading_level: layout.heading_level,
      page_break_before: layout.page_break_before,
      page_break_after: layout.page_break_after,
    };
    breaks.value =
      layout.page_break_before && layout.page_break_after
        ? "alone"
        : layout.page_break_before
          ? "before"
          : layout.page_break_after
            ? "after"
            : "none";
  },
  { immediate: true },
);

const headingOptions = [
  { label: "默认", value: 0 },
  ...[1, 2, 3, 4, 5, 6].map((level) => ({ label: `${level} 级`, value: level })),
];
const headingLevel = computed({
  get: () => draft.value.heading_level ?? 0,
  set: (value: number) => (draft.value.heading_level = value || null),
});

function save() {
  const layout: BlockLayout = {
    ...draft.value,
    page_break_before: breaks.value === "before" || breaks.value === "alone",
    page_break_after: breaks.value === "after" || breaks.value === "alone",
  };
  const isDefault =
    layout.align === "start" &&
    layout.heading_level === null &&
    !layout.page_break_before &&
    !layout.page_break_after;
  emit("save", isDefault ? null : layout);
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
      <NRadioGroup v-model:value="breaks" size="small">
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
