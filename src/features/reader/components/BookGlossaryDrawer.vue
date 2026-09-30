<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NButton, NDrawer, NDrawerContent, NInput, NPopconfirm, NSpin } from "naive-ui";
import type { BookTerm, BookTermInput } from "../../../api/readings";

const props = defineProps<{
  show: boolean;
  title: string;
  language: string;
  entries: BookTerm[];
  loading: boolean;
  saving: boolean;
  ready: boolean;
  error: string | null;
}>();
const emit = defineEmits<{
  (event: "close"): void;
  (event: "reload"): void;
  (event: "save", input: BookTermInput): void;
  (event: "remove", id: number): void;
}>();
const query = ref("");
const editing = ref(false);
const form = reactive<BookTermInput>({ id: null, term: "", reading: "", gloss: "", note: "" });
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return props.entries.filter((item) =>
    `${item.term}\n${item.reading ?? ""}\n${item.gloss}\n${item.note ?? ""}`
      .toLowerCase()
      .includes(q),
  );
});
function edit(entry?: BookTerm) {
  Object.assign(form, entry ?? { id: null, term: "", reading: "", gloss: "", note: "" });
  editing.value = true;
}
watch(
  () => props.entries,
  () => {
    editing.value = false;
  },
);
watch(
  () => props.show,
  () => {
    editing.value = false;
    query.value = "";
  },
);
</script>

<template>
  <NDrawer
    :show="show"
    :width="440"
    :style="{ maxWidth: '100vw' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    @update:show="
      (show) => {
        if (!show) emit('close');
      }
    "
  >
    <NDrawerContent title="本书词表" :closable="!saving">
      <p class="book-title">{{ title }}</p>
      <p class="glossary-hint">保存本书固定读音、统一译名和备注。当前生效于本地阅读与 AI 伴读。</p>
      <div class="glossary-toolbar">
        <NInput
          v-model:value="query"
          clearable
          placeholder="搜索词语、读音或译名"
          aria-label="搜索本书词表"
        />
        <NButton :disabled="loading || saving || !ready || editing" @click="edit()">新增</NButton>
      </div>
      <form v-if="editing" class="term-form" @submit.prevent="emit('save', { ...form })">
        <strong>{{ form.id === null ? "新增词条" : "编辑词条" }}</strong>
        <label
          >词语原文<NInput v-model:value="form.term" :maxlength="200" :disabled="saving"
        /></label>
        <label
          >固定读音（可选）<NInput
            :value="form.reading ?? ''"
            :maxlength="200"
            :placeholder="
              language.toLowerCase().startsWith('ja')
                ? '填写假名；多音词建议只修正当前位置'
                : '读音或音标（可选）'
            "
            :disabled="saving"
            @update:value="form.reading = $event"
        /></label>
        <label
          >统一译名（可选）<NInput v-model:value="form.gloss" :maxlength="2000" :disabled="saving"
        /></label>
        <label
          >备注（可选）<NInput
            :value="form.note ?? ''"
            type="textarea"
            :maxlength="2000"
            :autosize="{ minRows: 2, maxRows: 4 }"
            :disabled="saving"
            @update:value="form.note = $event"
        /></label>
        <div class="term-actions">
          <NButton :disabled="saving" @click="editing = false">取消</NButton
          ><NButton
            type="primary"
            attr-type="submit"
            :loading="saving"
            :disabled="!form.term.trim()"
            >保存词条</NButton
          >
        </div>
      </form>
      <div v-if="error" role="alert" class="glossary-error">
        <span>{{ error }}</span
        ><NButton v-if="!ready" size="small" :disabled="loading" @click="emit('reload')"
          >重新加载</NButton
        >
      </div>
      <div v-if="loading" class="glossary-empty"><NSpin size="small" />正在加载词表…</div>
      <p v-else-if="!filtered.length && !error" class="glossary-empty">
        {{
          entries.length ? "没有匹配的词条" : "还没有词条。点击「新增」，或从查词弹窗保存固定读音。"
        }}
      </p>
      <ul v-else class="term-list">
        <li v-for="entry in filtered" :key="entry.id">
          <div class="term-heading">
            <strong>{{ entry.term }}</strong
            ><span v-if="entry.reading">{{ entry.reading }}</span>
          </div>
          <p v-if="entry.gloss" class="term-gloss">{{ entry.gloss }}</p>
          <p v-if="entry.note" class="term-note">{{ entry.note }}</p>
          <div class="term-actions">
            <NButton
              size="small"
              quaternary
              :disabled="saving || loading || editing"
              @click="edit(entry)"
              >编辑</NButton
            >
            <NPopconfirm
              positive-text="删除"
              negative-text="保留"
              @positive-click="emit('remove', entry.id)"
            >
              <template #trigger
                ><NButton size="small" quaternary :disabled="saving || loading || editing"
                  >删除</NButton
                ></template
              >
              删除「{{ entry.term }}」？其固定读音将恢复为原有注音，当前位置修正仍保留。
            </NPopconfirm>
          </div>
        </li>
      </ul>
    </NDrawerContent>
  </NDrawer>
</template>

<style scoped>
.book-title {
  margin: 0 0 8px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
.glossary-hint {
  margin: 0 0 20px;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.8;
}
.glossary-toolbar {
  display: flex;
  gap: 8px;
}
.term-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin: 16px 0;
  padding: 16px;
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
}
.term-form label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
}
.term-list {
  list-style: none;
  margin: 12px 0 0;
  padding: 0;
}
.term-list li {
  border-bottom: 1px solid var(--border);
  padding: 16px 0;
  overflow-wrap: anywhere;
}
.term-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 10px;
}
.term-heading strong {
  font-size: 16px;
}
.term-heading span {
  color: var(--accent);
  font-size: 12px;
}
.term-gloss,
.term-note {
  margin: 8px 0 0;
  line-height: 1.7;
  white-space: pre-wrap;
}
.term-note {
  color: var(--text-muted);
  font-size: 12px;
}
.term-actions {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
}
.glossary-empty {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 32px 0;
  color: var(--text-muted);
  line-height: 1.8;
}
.glossary-error {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 16px 0;
  color: var(--danger);
  overflow-wrap: anywhere;
}
</style>
