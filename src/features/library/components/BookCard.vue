<script setup lang="ts">
import { MoreHorizontal } from "@lucide/vue";
import type { BookRecord } from "../../../api/books";
import { srpkgAssetUrl } from "../../../api/asset";

defineProps<{ book: BookRecord; tone: number }>();
const emit = defineEmits<{
  (e: "open"): void;
  /** Open the action menu at screen coordinates (⋯ button or right click). */
  (e: "menu", x: number, y: number): void;
}>();

function fromButton(event: MouseEvent) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  emit("menu", rect.left, rect.bottom + 4);
}
</script>

<template>
  <article
    class="book-card"
    tabindex="0"
    @click="emit('open')"
    @keydown.enter="emit('open')"
    @contextmenu.prevent="emit('menu', $event.clientX, $event.clientY)"
  >
    <div class="book-cover" :class="`book-cover--${tone % 4}`">
      <img
        v-if="book.cover_blob_path"
        :src="srpkgAssetUrl(book.library_id, book.cover_blob_path)"
        alt=""
        draggable="false"
      />
      <template v-else>
        <span class="book-cover__spine" />
        <strong class="book-cover__title">{{ book.title }}</strong>
        <span class="book-cover__author">{{ book.authors[0] }}</span>
      </template>
    </div>
    <div class="book-meta">
      <h2 :title="book.title">{{ book.title }}</h2>
      <button class="book-menu" type="button" aria-label="更多操作" @click.stop="fromButton">
        <MoreHorizontal :size="16" />
      </button>
    </div>
  </article>
</template>

<style scoped>
.book-card {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  border-radius: var(--radius-md);
  outline-offset: 4px;
  cursor: pointer;
}

.book-cover {
  position: relative;
  aspect-ratio: 0.7;
  overflow: hidden;
  border-radius: var(--radius-sm);
  padding: 18px 14px 14px 22px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  box-shadow: var(--shadow-md);
  transition:
    transform var(--transition-smooth),
    box-shadow var(--transition-smooth);
}

.book-card:hover .book-cover {
  transform: translateY(-4px);
  box-shadow: var(--shadow-lg);
}

.book-cover img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

/* Generated covers: four quiet, deep tones that sit well on the warm paper background. */
.book-cover--0 {
  background: linear-gradient(150deg, #34465a, #1b2532);
  color: #e3eaf3;
}
.book-cover--1 {
  background: linear-gradient(150deg, #7a4630, #3d1f13);
  color: #f6e3d8;
}
.book-cover--2 {
  background: linear-gradient(150deg, #36584a, #172a22);
  color: #dcefe2;
}
.book-cover--3 {
  background: linear-gradient(150deg, #4c4566, #231f35);
  color: #ece6f1;
}

.book-cover__spine {
  position: absolute;
  inset: 0 auto 0 0;
  width: 10px;
  background: linear-gradient(to right, rgb(0 0 0 / 0.22), rgb(255 255 255 / 0.06), transparent);
}

.book-cover__title {
  font-family: var(--font-reader);
  font-size: 16px;
  font-weight: 600;
  line-height: 1.4;
  display: -webkit-box;
  -webkit-line-clamp: 5;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.book-cover__author {
  font-size: 11px;
  opacity: 0.7;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.book-meta {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.book-meta h2 {
  flex: 1;
  min-width: 0;
  margin: 0;
  color: var(--text);
  font-size: 13.5px;
  font-weight: 600;
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.book-menu {
  flex-shrink: 0;
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  transition:
    color var(--transition-base),
    background var(--transition-base);
}

.book-menu:hover,
.book-menu:focus-visible {
  color: var(--text);
  background: var(--surface-muted);
}
</style>
