<script setup lang="ts">
import { ref } from "vue";
import { NButton, NInput, NModal } from "naive-ui";
import type { Token } from "../../../types/srpkg";
import type { BookTerm } from "../../../api/readings";

const props = defineProps<{
  token: Token;
  sentenceText: string;
  bookTerm: BookTerm | null;
  hasCorrection: boolean;
  saving: boolean;
  error: string | null;
}>();
const emit = defineEmits<{
  (event: "close"): void;
  (event: "restore"): void;
  (
    event: "save",
    value: { scope: "occurrence" | "book"; reading: string; gloss: string; note: string },
  ): void;
}>();
const scope = ref<"occurrence" | "book">("occurrence");
const reading = ref(props.token.phonetic ?? "");
const gloss = ref(props.bookTerm?.gloss ?? "");
const note = ref(props.bookTerm?.note ?? "");
</script>

<template>
  <NModal
    :show="true"
    preset="card"
    :title="`修正「${token.surface}」读音`"
    class="reading-dialog"
    :style="{ width: 'min(440px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="!saving"
    @update:show="
      (show) => {
        if (!show) emit('close');
      }
    "
  >
    <form class="reading-form" @submit.prevent="emit('save', { scope, reading, gloss, note })">
      <p class="reading-context">{{ sentenceText }}</p>
      <label
        >正确读音<NInput
          v-model:value="reading"
          autofocus
          :maxlength="200"
          placeholder="填写平假名或片假名"
          :disabled="saving"
      /></label>
      <fieldset :disabled="saving">
        <legend>应用范围</legend>
        <label><input v-model="scope" type="radio" value="occurrence" />仅当前这一处</label>
        <label><input v-model="scope" type="radio" value="book" />保存到本书词表</label>
      </fieldset>
      <p class="reading-hint">
        {{
          scope === "book"
            ? "适合人名、地名等固定读法，在本书匹配的词语上生效。已有的当前位置修正优先。"
            : "只修改选中的位置，不影响同一个词在其他句子中的读法。"
        }}
      </p>
      <template v-if="scope === 'book'">
        <label
          >统一译名（可选）<NInput v-model:value="gloss" :maxlength="2000" :disabled="saving"
        /></label>
        <label
          >备注（可选）<NInput
            v-model:value="note"
            :maxlength="2000"
            type="textarea"
            :autosize="{ minRows: 2, maxRows: 4 }"
            :disabled="saving"
        /></label>
      </template>
      <p v-if="error" role="alert" class="reading-error">{{ error }}</p>
      <div class="reading-actions">
        <NButton v-if="hasCorrection" quaternary :disabled="saving" @click="emit('restore')"
          >移除当前修正</NButton
        >
        <NButton :disabled="saving" @click="emit('close')">取消</NButton>
        <NButton attr-type="submit" type="primary" :loading="saving" :disabled="!reading.trim()"
          >保存读音</NButton
        >
      </div>
    </form>
  </NModal>
</template>

<style scoped>
.reading-form {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.reading-form > label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}
.reading-context {
  margin: 0;
  max-height: 120px;
  overflow: auto;
  padding: 12px;
  background: var(--surface-muted);
  border-radius: var(--radius-sm);
  line-height: 1.8;
  overflow-wrap: anywhere;
}
fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin: 0;
  padding: 0;
  border: 0;
  font-size: 13px;
}
legend {
  margin-bottom: 8px;
}
fieldset label {
  display: flex;
  align-items: center;
  gap: 4px;
}
.reading-hint {
  margin: 0;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.7;
}
.reading-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  flex-wrap: wrap;
}
.reading-error {
  margin: 0;
  color: var(--danger);
  overflow-wrap: anywhere;
}
</style>
