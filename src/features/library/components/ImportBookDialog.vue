<script setup lang="ts">
import { computed, ref } from "vue";
import { NModal, NInput, NSelect, NButton, NRadioGroup, NRadio } from "naive-ui";
import {
  commitBookImport,
  type ImportPreview,
  type WordMode,
  type BookRecord,
} from "../../../api/books";
import LanguageCapabilities from "../../../components/LanguageCapabilities.vue";
import type { LanguageCapability } from "../../../api/dictionary";
const props = defineProps<{ preview: ImportPreview }>();
const emit = defineEmits<{ close: []; imported: [book: BookRecord, existed: boolean] }>();
const title = ref(props.preview.title);
const authors = ref(props.preview.authors.join("、"));
const sourceLang = ref(props.preview.sourceLang);
const targetLang = ref(props.preview.targetLang || "zh-CN");
const wordMode = ref<WordMode>("auto");
const saving = ref(false);
const error = ref<string | null>(null);
const capabilities = ref<LanguageCapability[]>([]);
const languages = computed(() => {
  const base = capabilities.value.map((item) => ({ label: item.name, value: item.language }));
  if (!base.some((item) => item.value === props.preview.sourceLang) && props.preview.sourceLang)
    base.push({
      label: `包内语言（${props.preview.sourceLang}）`,
      value: props.preview.sourceLang,
    });
  return base;
});
const languageChanged = computed(
  () =>
    sourceLang.value.toLowerCase().split(/[-_]/)[0] !==
    props.preview.sourceLang.toLowerCase().split(/[-_]/)[0],
);
async function submit() {
  if (saving.value) return;
  saving.value = true;
  error.value = null;
  try {
    const result = await commitBookImport(props.preview.importId, {
      title: title.value.trim(),
      authors: authors.value
        .split(/[、,，]/)
        .map((a) => a.trim())
        .filter(Boolean),
      sourceLang: sourceLang.value,
      targetLang: targetLang.value,
      wordMode: wordMode.value,
    });
    emit("imported", result.book, result.alreadyExisted);
  } catch (cause) {
    error.value = String(cause);
  } finally {
    saving.value = false;
  }
}
</script>
<template>
  <NModal
    :show="true"
    preset="card"
    title="导入书籍"
    :style="{ width: 'min(640px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="!saving"
    @update:show="!$event && emit('close')"
  >
    <form class="import-form" @submit.prevent="submit">
      <p class="file-summary">
        {{ preview.fileName }} · {{ preview.chapterCount }} 章 · {{ preview.sentenceCount }} 句
      </p>
      <div class="content-flags">
        <span>原文</span
        ><span v-if="preview.translatedCount">译文 {{ preview.translatedCount }} 句 · 待复核</span
        ><span v-if="preview.hasTokens">已有分词</span
        ><span v-if="preview.hasPhonetics">已有注音</span>
      </div>
      <div class="import-fields">
        <label>书名<NInput v-model:value="title" :maxlength="500" :disabled="saving" /></label>
        <label
          >作者（可选）<NInput
            v-model:value="authors"
            placeholder="多位作者用顿号分隔"
            :disabled="saving"
        /></label>
        <label
          >原文语言<NSelect v-model:value="sourceLang" :options="languages" :disabled="saving"
        /></label>
        <label
          >翻译目标<NSelect
            v-model:value="targetLang"
            :options="[
              { label: '简体中文', value: 'zh-CN' },
              { label: '英语', value: 'en' },
              { label: '日语', value: 'ja' },
              ...(!['zh-CN', 'en', 'ja'].includes(preview.targetLang)
                ? [{ label: preview.targetLang, value: preview.targetLang }]
                : []),
            ]"
            :disabled="saving"
        /></label>
      </div>
      <p v-if="languageChanged && preview.hasTokens" class="import-notice">
        原文语言已改变，将重新准备词语切分，不沿用旧语言的分词和注音。正文、句子编号与译文保留。
      </p>
      <fieldset :disabled="saving">
        <legend>阅读辅助</legend>
        <NRadioGroup v-model:value="wordMode"
          ><NRadio value="auto">自动匹配资源</NRadio
          ><NRadio value="sentence">句级阅读</NRadio></NRadioGroup
        >
      </fieldset>
      <LanguageCapabilities :language="sourceLang" @capabilities="capabilities = $event" />
      <details>
        <summary>预览原文</summary>
        <p class="text-preview">{{ preview.excerpt }}</p>
      </details>
      <p v-if="error" role="alert" class="import-error">{{ error }}</p>
      <div class="import-actions">
        <NButton :disabled="saving" @click="emit('close')">取消</NButton
        ><NButton attr-type="submit" type="primary" :loading="saving" :disabled="!title.trim()"
          >导入书架</NButton
        >
      </div>
    </form>
  </NModal>
</template>
<style scoped>
.import-form {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.file-summary {
  margin: 0;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}
.content-flags {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  font-size: 12px;
  color: var(--accent);
}
.content-flags span {
  padding: 3px 8px;
  background: var(--accent-soft);
  border-radius: var(--radius-xs);
}
.import-fields {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}
/* Scoped to the field grid: a bare `label` rule also hits the radios' own <label> roots. */
.import-fields label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}
fieldset {
  border: 0;
  padding: 0;
  margin: 0;
}
legend {
  margin-bottom: 8px;
  padding: 0;
  font-size: 13px;
}
.import-notice {
  margin: 0;
  font-size: 12px;
  color: var(--text-muted);
  line-height: 1.7;
}
.text-preview {
  white-space: pre-wrap;
  max-height: 150px;
  overflow: auto;
  line-height: 1.8;
}
.import-error {
  color: var(--danger);
  overflow-wrap: anywhere;
}
.import-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
@media (max-width: 520px) {
  .import-fields {
    grid-template-columns: 1fr;
  }
}
</style>
