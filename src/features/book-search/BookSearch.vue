<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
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
let generation = 0;
async function search() {
  const request = ++generation;
  const term = query.value.trim();
  matches.value = [];
  completedChapters.value = 0;
  busy.value = false;
  error.value = null;
  if (!term) return;
  busy.value = true;
  error.value = null;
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
  },
);
onBeforeUnmount(cancel);
</script>

<template>
  <section class="book-search">
    <form @submit.prevent="search">
      <label>搜索原文、译文与注释<input v-model="query" maxlength="200" type="search" /></label
      ><button type="submit">搜索</button
      ><button v-if="busy" type="button" @click="cancel">取消</button>
    </form>
    <p v-if="busy" role="status">已搜索 {{ completedChapters }} / {{ chapters.length }} 章</p>
    <p v-if="error" role="alert">{{ error }}</p>
    <p>
      {{ matches.length >= 300 ? "显示前 300 项，请缩小搜索范围" : `${matches.length} 项结果` }}
    </p>
    <ol>
      <li v-for="(match, index) in matches" :key="index">
        <button @click="emit('navigate', match)">
          <small>{{ match.chapterTitle }} · {{ match.kind }}</small
          ><span>{{ match.excerpt }}</span>
        </button>
      </li>
    </ol>
  </section>
</template>

<style scoped>
.book-search {
  font: 14px/1.7 var(--font-ui);
}
form {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: end;
}
label {
  display: grid;
  flex: 1;
  gap: 6px;
}
input,
button {
  font: inherit;
  color: inherit;
  background: transparent;
  border: 1px solid var(--r-border);
  border-radius: 4px;
  padding: 8px;
}
button {
  cursor: pointer;
}
ol {
  list-style: none;
  padding: 0;
}
li button {
  display: grid;
  gap: 4px;
  width: 100%;
  border: 0;
  border-bottom: 1px solid var(--r-border);
  text-align: left;
}
small {
  color: var(--r-text-dim);
}
span {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
