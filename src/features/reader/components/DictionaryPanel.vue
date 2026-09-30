<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NInput, NSelect, NButton, useMessage } from "naive-ui";
import DictionaryResults from "./DictionaryResults.vue";
import LanguageCapabilities from "../../../components/LanguageCapabilities.vue";
import { useManualDictionary } from "../composables/useManualDictionary";
import type { LanguageCapability } from "../../../api/dictionary";
const props = withDefaults(
  defineProps<{ language?: string; canAskAi?: boolean; bookId?: string; bookTitle?: string }>(),
  { language: "ja", canAskAi: false, bookId: undefined, bookTitle: undefined },
);
const emit = defineEmits<{ "ask-ai": [query: string] }>();
const selected = ref(props.language.toLowerCase().split(/[-_]/)[0]);
const capabilities = ref<LanguageCapability[]>([]);
const languages = computed(() => {
  const options = capabilities.value.map((item) => ({ label: item.name, value: item.language }));
  if (!options.some((item) => item.value === selected.value))
    options.push({ label: selected.value, value: selected.value });
  return options;
});
const preferred = ref("zh-CN");
const query = ref("");
const message = useMessage();
const lookup = useManualDictionary(undefined, {
  source: () => ({
    libraryId: props.bookId ?? null,
    projectId: null,
    sourceTitle: props.bookTitle ?? null,
    chapterId: null,
    chapterTitle: null,
    chapterFile: null,
    blockId: null,
    sentenceId: null,
  }),
  onError: (msg) => message.warning(msg),
});
const submitted = ref("");
async function search() {
  submitted.value = query.value.trim();
  await lookup.lookup(selected.value, preferred.value, submitted.value);
}
watch([selected, preferred], () => {
  lookup.clear();
  submitted.value = "";
});
</script>
<template>
  <section class="dictionary-panel">
    <div class="dictionary-languages">
      <label>查询语言<NSelect v-model:value="selected" :options="languages" /></label
      ><label
        >优先释义<NSelect
          v-model:value="preferred"
          :options="[
            { label: '中文', value: 'zh-CN' },
            { label: '英文', value: 'en' },
          ]"
      /></label>
    </div>
    <form class="dictionary-search" @submit.prevent="search">
      <NInput
        v-model:value="query"
        :maxlength="200"
        clearable
        placeholder="输入单词或短语"
        aria-label="词典查询内容"
      /><NButton
        attr-type="submit"
        type="primary"
        :disabled="!query.trim()"
        :loading="lookup.status.value === 'loading'"
        >查询</NButton
      >
    </form>
    <div aria-live="polite">
      <p v-if="lookup.status.value === 'idle'" class="dictionary-hint">
        无需选中正文，输入词语即可查询。
      </p>
      <p v-else-if="lookup.status.value === 'loading'">正在查词…</p>
      <DictionaryResults
        v-else-if="lookup.status.value === 'ok'"
        :entries="lookup.entries.value"
        :source="lookup.source.value"
      />
      <p v-else-if="lookup.status.value === 'not_found'">
        词典未收录「{{ submitted }}」，可换用原形或短一些的词组。
      </p>
      <p v-else-if="lookup.status.value === 'missing_dictionary'">尚未安装该语言的释义词典。</p>
      <p v-else-if="lookup.status.value === 'unsupported_language'">暂未接入该语言的离线词典。</p>
      <p v-else role="alert" class="dictionary-error">查询失败：{{ lookup.error.value }}</p>
    </div>
    <NButton
      v-if="canAskAi && query.trim()"
      @click="
        emit(
          'ask-ai',
          `请解释${selected === 'en' ? '英语' : selected === 'ja' ? '日语' : selected}词语「${query.trim()}」`,
        )
      "
      >让 AI 解释这个词</NButton
    >
    <details class="dictionary-resources">
      <summary>语言资源</summary>
      <LanguageCapabilities :language="selected" @capabilities="capabilities = $event" />
    </details>
  </section>
</template>
<style scoped>
.dictionary-panel {
  display: flex;
  flex-direction: column;
  gap: 20px;
}
.dictionary-languages {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}
.dictionary-languages label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
}
.dictionary-search {
  display: flex;
  gap: 8px;
}
.dictionary-hint {
  color: var(--text-muted);
}
.dictionary-error {
  color: var(--danger);
  overflow-wrap: anywhere;
}
.dictionary-resources {
  border-top: 1px solid var(--border);
  padding-top: 16px;
}
summary {
  cursor: pointer;
  color: var(--text-muted);
  margin-bottom: 12px;
}
</style>
