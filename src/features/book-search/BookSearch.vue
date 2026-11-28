<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import { NButton, NInput } from "naive-ui";
import type { Chapter, ChapterMeta } from "../../types/srpkg";
import { searchChapter, type BookSearchMatch } from "./model";

const props = defineProps<{
  chapters: ChapterMeta[];
  loadChapter: (file: string) => Promise<Chapter>;
}>();
const emit = defineEmits<{ (event: "navigate", match: BookSearchMatch): void }>();
const query = ref("");
const matches = ref<BookSearchMatch[]>([]);
const busy = ref(false);
const completedChapters = ref(0);
const error = ref<string | null>(null);
// Whether a search has run, so "0 项结果" does not show before the first one.
const searched = ref(false);
let generation = 0;
async function search() {
  const request = ++generation;
  const term = query.value.trim();
  matches.value = [];
  completedChapters.value = 0;
  busy.value = false;
  error.value = null;
  searched.value = Boolean(term);
  if (!term) return;
  busy.value = true;
  try {
    for (const meta of props.chapters) {
      const chapter = await props.loadChapter(meta.file);
      if (request !== generation) return;
      matches.value.push(...searchChapter(chapter, meta, term, 300 - matches.value.length));
      completedChapters.value++;
      if (matches.value.length >= 300) break;
    }
  } catch (cause) {
    if (request === generation) error.value = String(cause);
  } finally {
    if (request === generation) busy.value = false;
  }
}
function cancel() {
  generation++;
  busy.value = false;
}
watch(
  () => props.chapters,
  () => {
    cancel();
    matches.value = [];
    searched.value = false;
  },
);
onBeforeUnmount(cancel);
</script>

<template>
  <section class="book-search">
    <form class="search-form" @submit.prevent="search">
      <NInput
        v-model:value="query"
        :maxlength="200"
        clearable
        placeholder="搜索原文、译文与注释"
        :input-props="{ type: 'search', 'aria-label': '搜索原文、译文与注释' }"
      />
      <NButton v-if="busy" @click="cancel">取消</NButton>
      <NButton v-else type="primary" attr-type="submit" :disabled="!query.trim()">搜索</NButton>
    </form>
    <p v-if="error" class="search-status search-status--error" role="alert">{{ error }}</p>
    <p v-else-if="busy" class="search-status" role="status">
      已搜索 {{ completedChapters }} / {{ chapters.length }} 章 · {{ matches.length }} 项结果
    </p>
    <p v-else-if="searched" class="search-status">
      {{ matches.length >= 300 ? "显示前 300 项，请缩小搜索范围" : `${matches.length} 项结果` }}
    </p>
    <p v-else class="search-status">在全书的原文、译文和注释里查找，按回车开始。</p>
    <ol class="search-results">
      <li v-for="(match, index) in matches" :key="index">
        <button type="button" @click="emit('navigate', match)">
          <small>{{ match.chapterTitle }} · {{ match.kind }}</small
          ><span>{{ match.excerpt }}</span>
        </button>
      </li>
    </ol>
  </section>
</template>

<style scoped>
/* Rendered inside a drawer teleported to <body>, so only the global tokens apply here. */
.book-search {
  font: 14px/1.7 var(--font-ui);
}
.search-form {
  display: flex;
  gap: 8px;
}
.search-status {
  margin: 12px 0 0;
  color: var(--text-muted);
  font-size: 12px;
}
.search-status--error {
  color: var(--danger);
}
.search-results {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
}
.search-results button {
  display: grid;
  gap: 2px;
  width: 100%;
  border: 0;
  border-bottom: 1px solid var(--border);
  border-radius: var(--radius-xs);
  padding: 10px 8px;
  color: var(--text);
  background: transparent;
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-base);
}
.search-results button:hover {
  background: var(--surface-muted);
}
.search-results small {
  color: var(--text-muted);
  font-size: 12px;
}
.search-results span {
  font-family: var(--font-reader);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
