<script setup lang="ts">
import { computed, ref, toRaw, watch } from "vue";
import type { Block } from "../../../types/srpkg";
import { defaultBlockLayout, type BlockLayout } from "../../../types/layout";
import { sourceLines } from "../../book-layout/model/sourceLines";

const props = defineProps<{ block: Block }>();
const emit = defineEmits<{ (event: "save", layout: BlockLayout): void }>();
const draft = ref(defaultBlockLayout());
const lines = computed(() => sourceLines(props.block.sentences));
const hasPendingChanges = computed(
  () => JSON.stringify(draft.value) !== JSON.stringify(props.block.layout ?? defaultBlockLayout()),
);
defineExpose({ hasPendingChanges });
// Content edits clone the block too; only actual layout changes replace this draft.
watch(() => JSON.stringify([props.block.id, props.block.layout]), resetDraft, { immediate: true });

function resetDraft() {
  draft.value = structuredClone(toRaw(props.block.layout ?? defaultBlockLayout()));
}

function changeMode() {
  draft.value.lines =
    draft.value.mode === "composed"
      ? lines.value.map((line, index) => ({ sentence_id: line[0].id, row: index, inset_em: 0 }))
      : [];
}

function fillWave() {
  draft.value.mode = "composed";
  draft.value.page_break_before = true;
  draft.value.page_break_after = true;
  draft.value.lines = lines.value.map((line, index) => ({
    sentence_id: line[0].id,
    row: index * 1.25,
    inset_em: 2 * (1 - Math.cos((index * Math.PI) / 2)),
  }));
}

function save() {
  emit("save", structuredClone(toRaw(draft.value)));
}
</script>

<template>
  <form class="layout-form" @submit.prevent="save">
    <label
      >排版方式
      <select v-model="draft.mode" @change="changeMode">
        <option value="flow">正文自动换行</option>
        <option value="composed">保留逐行构图</option>
      </select>
    </label>
    <label
      >对齐
      <select v-model="draft.align">
        <option value="start">左对齐</option>
        <option value="center">居中</option>
        <option value="end">右对齐</option>
      </select>
    </label>
    <label v-if="block.type === 'heading'"
      >标题级别
      <select v-model="draft.heading_level">
        <option :value="null">默认</option>
        <option v-for="level in 6" :key="level" :value="level">{{ level }} 级</option>
      </select>
    </label>
    <label class="check"><input v-model="draft.page_break_before" type="checkbox" />段前分页</label>
    <label class="check"><input v-model="draft.page_break_after" type="checkbox" />段后分页</label>
    <label v-if="draft.page_break_before && draft.page_break_after"
      >页面纵向位置
      <input v-model.number="draft.vertical_position" type="range" min="0" max="1" step="0.05" />
      <small>{{ Math.round(draft.vertical_position * 100) }}% · 0% 顶部，50% 居中，100% 底部</small>
    </label>
    <template v-if="draft.mode === 'composed'">
      <p>每行保留原文换行。行位置以行距为单位，缩进以字宽为单位。</p>
      <button type="button" @click="fillWave">填入波浪示例</button>
      <div v-for="(line, index) in draft.lines" :key="line.sentence_id" class="line-position">
        <span :title="lines[index]?.map((s) => s.text).join('')">第 {{ index + 1 }} 行</span>
        <label
          >行位置<input
            v-model.number="line.row"
            type="number"
            min="0"
            max="1024"
            step="0.25"
            required
        /></label>
        <label
          >缩进<input
            v-model.number="line.inset_em"
            type="number"
            min="0"
            max="256"
            step="0.25"
            required
        /></label>
      </div>
    </template>
    <button type="submit">应用排版</button>
    <button v-if="hasPendingChanges" type="button" @click="resetDraft">还原未应用的排版</button>
  </form>
</template>

<style scoped>
.layout-form {
  display: grid;
  gap: 12px;
}
label {
  display: grid;
  gap: 5px;
}
label.check {
  display: flex;
  align-items: center;
  gap: 8px;
}
input,
select,
button {
  font: inherit;
  color: inherit;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 4px;
  padding: 5px;
  min-width: 0;
}
input[type="range"] {
  padding: 0;
}
button {
  cursor: pointer;
}
p,
small {
  margin: 0;
  color: var(--r-text-dim);
  line-height: 1.6;
}
.line-position {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  gap: 8px;
  align-items: end;
}
.line-position span {
  padding-bottom: 5px;
}
</style>
