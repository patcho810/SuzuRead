<script setup lang="ts">
import { MoreHorizontal } from "@lucide/vue";
import { NPopconfirm } from "naive-ui";
import type { PackageRecord } from "../../../api/package";

withDefaults(defineProps<{ pkg: PackageRecord; index?: number; compact?: boolean }>(), {
  index: 0,
  compact: false,
});
const emit = defineEmits<{ (e: "click"): void; (e: "delete"): void; (e: "backup"): void }>();
</script>

<template>
  <article class="book-card" :class="{ 'book-card--compact': compact }" @click="emit('click')">
    <div class="book-cover-wrapper">
      <div class="book-cover" :class="`book-cover--${index % 4}`">
        <div class="book-spine-shadow" />
        <div class="book-page-edge" />
        <div class="book-cover__inner">
          <div class="book-cover__top">
            <span class="book-cover__language">{{ pkg.source_lang.toUpperCase() }}</span>
            <span class="book-cover__target">{{ pkg.target_lang.toUpperCase() }}</span>
          </div>
          <strong class="book-cover__title">{{ pkg.title }}</strong>
          <div class="book-cover__footer">
            <div class="book-cover__line" />
            <span class="book-cover__author">{{ pkg.authors[0] ?? "SuzuRead" }}</span>
          </div>
        </div>
      </div>
    </div>
    <div class="book-meta">
      <div class="book-title-line">
        <button
          class="book-menu"
          type="button"
          title="备份作品、编辑状态与术语表"
          @click.stop="emit('backup')"
        >
          备份
        </button>
        <h2 :title="pkg.title">{{ pkg.title }}</h2>
        <NPopconfirm @positive-click="emit('delete')">
          <template #trigger>
            <button class="book-menu" type="button" aria-label="移除书籍" title="移除" @click.stop>
              <MoreHorizontal :size="16" />
            </button>
          </template>
          确定从书架移除《{{ pkg.title }}》？阅读进度也会删除。
        </NPopconfirm>
      </div>
      <p class="book-author">{{ pkg.authors.length ? pkg.authors.join("、") : "未知作者" }}</p>
      <div class="book-tags">
        <span class="book-lang-badge">
          {{ pkg.source_lang.toUpperCase() }} → {{ pkg.target_lang.toUpperCase() }}
        </span>
      </div>
    </div>
  </article>
</template>

<style scoped>
.book-card {
  min-width: 0;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  transition: transform var(--transition-base);
}

.book-cover-wrapper {
  position: relative;
  perspective: 1000px;
}

.book-cover {
  position: relative;
  aspect-ratio: 0.72;
  border-radius: var(--radius-md);
  overflow: hidden;
  box-shadow: var(--shadow-md);
  transition:
    transform var(--transition-smooth),
    box-shadow var(--transition-smooth);
}

.book-card:hover .book-cover {
  transform: translateY(-5px) rotateY(-2deg);
  box-shadow: var(--shadow-lg);
}

/* Modern Morandi & Deep Gradients */
.book-cover--0 {
  background: linear-gradient(140deg, #2b3a4a 0%, #151d28 100%);
  color: #e2eafc;
}

.book-cover--1 {
  background: linear-gradient(140deg, #6c3b24 0%, #381a0e 100%);
  color: #fae1dd;
}

.book-cover--2 {
  background: linear-gradient(140deg, #284b3e 0%, #11251e 100%);
  color: #d8f3dc;
}

.book-cover--3 {
  background: linear-gradient(140deg, #443e5e 0%, #1f1b30 100%);
  color: #f2e9e4;
}

/* Spine light & shadow simulation */
.book-spine-shadow {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 28px;
  background: linear-gradient(
    to right,
    rgba(255, 255, 255, 0.15) 0%,
    rgba(255, 255, 255, 0.05) 12%,
    rgba(0, 0, 0, 0.25) 30%,
    rgba(0, 0, 0, 0.08) 70%,
    transparent 100%
  );
  pointer-events: none;
  z-index: 3;
}

.book-page-edge {
  position: absolute;
  top: 0;
  bottom: 0;
  right: 0;
  width: 4px;
  background: linear-gradient(
    to left,
    rgba(255, 255, 255, 0.2) 0%,
    rgba(0, 0, 0, 0.15) 50%,
    transparent 100%
  );
  pointer-events: none;
  z-index: 3;
}

.book-cover__inner {
  position: absolute;
  inset: 12px 14px 12px 20px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: var(--radius-sm);
  padding: 12px 10px;
  z-index: 2;
  background: rgba(0, 0, 0, 0.04);
}

.book-cover__top {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.book-cover__language,
.book-cover__target {
  font: 9px var(--font-label);
  font-weight: 700;
  letter-spacing: 0.12em;
  opacity: 0.75;
}

.book-cover__title {
  font-family: var(--font-reader);
  font-size: 16px;
  font-weight: 600;
  line-height: 1.35;
  display: -webkit-box;
  -webkit-line-clamp: 4;
  -webkit-box-orient: vertical;
  overflow: hidden;
  text-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
}

.book-cover__footer {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.book-cover__line {
  height: 1px;
  background: currentColor;
  opacity: 0.25;
}

.book-cover__author {
  font-size: 10px;
  opacity: 0.8;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.book-meta {
  padding-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.book-title-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.book-meta h2 {
  margin: 0;
  font-size: 13.5px;
  font-weight: 650;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: 1.3;
}

.book-author {
  margin: 0;
  font-size: 12px;
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.book-tags {
  display: flex;
  align-items: center;
  margin-top: 2px;
}

.book-lang-badge {
  font: 10px var(--font-label);
  font-weight: 600;
  color: var(--text-faint);
  background: var(--surface-muted);
  padding: 1px 6px;
  border-radius: var(--radius-xs);
}

.book-menu {
  width: 24px;
  height: 24px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  opacity: 0;
  transition: all var(--transition-base);
  flex-shrink: 0;
}

.book-card:hover .book-menu,
.book-menu:focus-visible {
  opacity: 1;
}

.book-menu:hover {
  color: var(--text);
  background: var(--surface-muted);
}

/* Compact List View */
.book-card--compact {
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr);
  align-items: center;
  gap: 16px;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  border: 1px solid transparent;
  transition: all var(--transition-base);
}

.book-card--compact:hover {
  background: var(--surface);
  border-color: var(--border);
  box-shadow: var(--shadow-sm);
}

.book-card--compact .book-cover {
  width: 44px;
  height: 60px;
  aspect-ratio: auto;
  border-radius: var(--radius-sm);
}

.book-card--compact .book-cover__inner {
  display: none;
}

.book-card--compact .book-card:hover .book-cover {
  transform: none;
}

.book-card--compact .book-meta {
  padding-top: 0;
}
</style>
