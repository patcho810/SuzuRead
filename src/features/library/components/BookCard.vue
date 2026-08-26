<script setup lang="ts">
import { MoreHorizontal } from "@lucide/vue";
import { NPopconfirm } from "naive-ui";
import type { PackageRecord } from "../../../api/package";

withDefaults(defineProps<{ pkg: PackageRecord; index?: number; compact?: boolean }>(), {
  index: 0,
  compact: false,
});
const emit = defineEmits<{ (e: "click"): void; (e: "delete"): void }>();
</script>

<template>
  <article class="book-card" :class="{ 'book-card--compact': compact }" @click="emit('click')">
    <div class="book-cover" :class="`book-cover--${index % 4}`">
      <span class="book-cover__language">{{ pkg.source_lang.toUpperCase() }}</span>
      <strong>{{ pkg.title }}</strong>
      <span class="book-cover__author">{{ pkg.authors[0] ?? "SuzuRead" }}</span>
      <div class="book-cover__rule" />
    </div>
    <div class="book-meta">
      <div class="book-title-line">
        <h2>{{ pkg.title }}</h2>
        <NPopconfirm @positive-click="emit('delete')">
          <template #trigger>
            <button class="book-menu" type="button" aria-label="移除书籍" title="移除" @click.stop>
              <MoreHorizontal :size="18" />
            </button>
          </template>
          确定从书架移除《{{ pkg.title }}》？阅读进度也会删除。
        </NPopconfirm>
      </div>
      <p>{{ pkg.authors.length ? pkg.authors.join("、") : "未知作者" }}</p>
      <small>{{ pkg.source_lang.toUpperCase() }} → {{ pkg.target_lang.toUpperCase() }}</small>
    </div>
  </article>
</template>

<style scoped>
.book-card {
  min-width: 0;
  cursor: pointer;
}
.book-cover {
  position: relative;
  aspect-ratio: 0.7;
  display: flex;
  flex-direction: column;
  justify-content: center;
  overflow: hidden;
  border: 1px solid rgba(87, 60, 39, 0.12);
  border-radius: var(--radius-md);
  padding: 20px 17px;
  color: #473a31;
  background: #e8ded0;
  box-shadow: var(--shadow-sm);
  transition:
    transform 160ms ease,
    box-shadow 160ms ease;
}
.book-card:hover .book-cover {
  transform: translateY(-3px);
  box-shadow: var(--shadow-md);
}
.book-cover--1 {
  color: #efe5d7;
  background: #5d4a3d;
}
.book-cover--2 {
  color: #49362a;
  background: #d9c7ae;
}
.book-cover--3 {
  color: #e9e2d9;
  background: #75685a;
}
.book-cover::after {
  content: "";
  position: absolute;
  inset: 8px;
  border: 1px solid currentColor;
  border-radius: 7px;
  opacity: 0.18;
}
.book-cover__language {
  position: absolute;
  top: 17px;
  left: 17px;
  font: 9px var(--font-label);
  letter-spacing: 0.16em;
}
.book-cover strong {
  position: relative;
  z-index: 1;
  font-family: var(--font-reader);
  font-size: 18px;
  line-height: 1.25;
  overflow-wrap: anywhere;
}
.book-cover__author {
  position: relative;
  z-index: 1;
  margin-top: 10px;
  font-size: 10px;
  line-height: 1.4;
}
.book-cover__rule {
  position: absolute;
  right: 15px;
  top: 14%;
  bottom: 14%;
  width: 3px;
  border-left: 1px solid currentColor;
  border-right: 1px solid currentColor;
  opacity: 0.22;
}
.book-meta {
  padding-top: 12px;
}
.book-title-line {
  display: flex;
  align-items: flex-start;
  gap: 4px;
}
.book-meta h2 {
  min-width: 0;
  flex: 1;
  margin: 0;
  overflow: hidden;
  color: var(--text);
  font-size: 13px;
  font-weight: 700;
  line-height: 1.4;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.book-meta p {
  margin: 4px 0 0;
  overflow: hidden;
  color: var(--text-muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.book-meta small {
  display: block;
  margin-top: 5px;
  color: var(--text-faint);
  font: 9px var(--font-label);
}
.book-menu {
  width: 24px;
  height: 22px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 5px;
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  opacity: 0;
}
.book-card:hover .book-menu,
.book-menu:focus-visible {
  opacity: 1;
}
.book-menu:hover {
  color: var(--text);
  background: var(--surface-muted);
}
.book-card--compact {
  display: grid;
  grid-template-columns: 48px minmax(0, 1fr);
  align-items: center;
  gap: 14px;
  min-height: 66px;
  border-bottom: 1px solid var(--border);
}
.book-card--compact .book-cover {
  width: 40px;
  height: 52px;
  border-radius: 5px;
  padding: 5px;
}
.book-card--compact .book-cover strong,
.book-card--compact .book-cover__author,
.book-card--compact .book-cover__language {
  display: none;
}
.book-card--compact .book-meta {
  padding: 0;
}
</style>
