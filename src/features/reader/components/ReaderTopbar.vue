<script setup lang="ts">
// 阅读页顶栏：大返回键 + 书名 + 三视图切换（原文/注音/双语）。
import { NButton, NButtonGroup, NTooltip } from "naive-ui";
import { useRouter } from "vue-router";
import type { ViewMode } from "../types";

defineProps<{
  bookTitle: string;
  viewMode: ViewMode;
}>();

const emit = defineEmits<{
  (e: "update:viewMode", value: ViewMode): void;
}>();

const router = useRouter();
</script>

<template>
  <header class="reader-topbar">
    <div class="reader-title">
      <NTooltip trigger="hover">
        <template #trigger>
          <NButton quaternary class="back-button" @click="router.push({ name: 'library' })">
            ←
          </NButton>
        </template>
        返回书架
      </NTooltip>
      <strong class="reader-title__book">{{ bookTitle }}</strong>
    </div>

    <div class="reader-actions">
      <NButtonGroup>
        <NButton
          :type="viewMode === 'original' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'original')"
        >
          原文
        </NButton>
        <NButton
          :type="viewMode === 'ruby' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'ruby')"
        >
          注音
        </NButton>
        <NButton
          :type="viewMode === 'bilingual' ? 'primary' : 'default'"
          @click="emit('update:viewMode', 'bilingual')"
        >
          双语
        </NButton>
      </NButtonGroup>
      <NTooltip trigger="hover">
        <template #trigger>
          <NButton quaternary circle class="icon-button">⋯</NButton>
        </template>
        阅读设置将在后续接入
      </NTooltip>
    </div>
  </header>
</template>

<style scoped>
.reader-topbar {
  height: 78px;
  border-bottom: 1px solid #30332f;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 0 20px;
  background: #171918;
}

.reader-title,
.reader-actions {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.back-button {
  width: 44px;
  height: 44px;
  color: #f1efe7;
  font-size: 24px;
  line-height: 1;
}

.reader-title__book {
  max-width: 420px;
  overflow: hidden;
  font-size: 18px;
  line-height: 1.25;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.icon-button {
  color: #f1efe7;
}

@media (max-width: 680px) {
  .reader-topbar {
    height: auto;
    min-height: 78px;
    align-items: stretch;
    flex-direction: column;
    padding: 12px;
  }

  .reader-title,
  .reader-actions {
    width: 100%;
    justify-content: space-between;
  }
}
</style>
