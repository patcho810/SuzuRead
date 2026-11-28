<script setup lang="ts">
import { ref, watch } from "vue";
import { NButton, NInput, NModal } from "naive-ui";

const props = defineProps<{ text: string | null }>();
const emit = defineEmits<{ (e: "save", text: string): void; (e: "close"): void }>();
const draft = ref("");
watch(
  () => props.text,
  (value) => (draft.value = value ?? ""),
  { immediate: true },
);
</script>

<template>
  <NModal
    :show="text !== null"
    preset="card"
    title="编辑原文"
    style="width: min(600px, 92vw)"
    @update:show="!$event && emit('close')"
  >
    <NInput
      v-model:value="draft"
      type="textarea"
      :autosize="{ minRows: 3, maxRows: 12 }"
      placeholder="原文"
      @keydown.ctrl.enter.prevent="emit('save', draft)"
    />
    <p class="hint">空格与换行会原样保留。修改不跨越注释或注音时，它们会自动跟随移动。</p>
    <template #action>
      <div class="actions">
        <NButton @click="emit('close')">取消</NButton>
        <NButton type="primary" :disabled="draft === text" @click="emit('save', draft)"
          >保存</NButton
        >
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.hint {
  margin: 8px 0 0;
  color: var(--text-muted);
  font-size: 12px;
}
.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
