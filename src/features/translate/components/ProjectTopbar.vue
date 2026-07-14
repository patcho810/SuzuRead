<script setup lang="ts">
// 翻译编辑器顶栏：对齐阅读页顶栏（78px，同色，唯一底边细线）。
// 收纳章节选择器（从原左栏迁来）+ dirty/saving 读数 + 撤销/重做/保存/导出 +
// 术语/AI/历史面板开关 + ⋯ 排版浮窗（复用阅读页 TypographySettings，共享排版偏好）。
import { computed } from "vue";
import { NButton, NButtonGroup, NSelect, NTooltip } from "naive-ui";
import TypographySettings from "../../reader/components/TypographySettings.vue";
import type { ChapterMeta } from "../../../types/srpkg";

const props = defineProps<{
  title: string;
  /** 章节目录（来自 manifest.chapters）。 */
  chapters: ChapterMeta[];
  /** 当前章节文件（manifest.chapters[].file），与选择器双向绑定。 */
  currentChapterFile: string | null;
  dirty: boolean;
  saving: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** 面板显隐（受控，父层状态在 translateSession store）。 */
  showGlossary: boolean;
  showAi: boolean;
  showHistory: boolean;
}>();

const emit = defineEmits<{
  (e: "back"): void;
  (e: "save"): void;
  (e: "undo"): void;
  (e: "redo"): void;
  (e: "export"): void;
  (e: "update:currentChapterFile", value: string): void;
  (e: "update:showGlossary", value: boolean): void;
  (e: "update:showAi", value: boolean): void;
  (e: "update:showHistory", value: boolean): void;
}>();

// 选择器选项：value=章节文件（切章的键），label=标题（缺则退回 id）。单章时不展示。
const chapterOptions = computed(() =>
  props.chapters.map((ch) => ({ label: ch.title || ch.id, value: ch.file })),
);
</script>

<template>
  <header class="project-topbar">
    <div class="pt-left">
      <NTooltip trigger="hover">
        <template #trigger>
          <NButton quaternary class="back-button" @click="emit('back')">←</NButton>
        </template>
        返回工程列表
      </NTooltip>
      <strong class="pt-title">{{ title }}</strong>
      <NSelect
        v-if="chapterOptions.length > 1"
        class="chapter-select"
        size="small"
        :options="chapterOptions"
        :value="currentChapterFile"
        @update:value="emit('update:currentChapterFile', $event)"
      />
    </div>

    <div class="pt-right">
      <span class="pt-status" :class="{ 'pt-status--dirty': dirty }">
        <template v-if="saving">保存中…</template>
        <template v-else-if="dirty">未保存</template>
        <template v-else>已保存</template>
      </span>

      <NButtonGroup size="small">
        <NTooltip>
          <template #trigger>
            <NButton quaternary :disabled="!canUndo" @click="emit('undo')">撤销</NButton>
          </template>
          撤销 (Ctrl+Z)
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton quaternary :disabled="!canRedo" @click="emit('redo')">重做</NButton>
          </template>
          重做 (Ctrl+Shift+Z)
        </NTooltip>
      </NButtonGroup>

      <NButton size="small" :loading="saving" :disabled="!dirty && !saving" @click="emit('save')">
        保存
      </NButton>
      <NButton size="small" type="primary" @click="emit('export')">导出 .srpkg</NButton>

      <!-- 面板开关：术语（左）/ AI（右上）/ 历史（右下），激活态主色高亮。 -->
      <NButtonGroup size="small">
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              :type="showGlossary ? 'primary' : 'default'"
              @click="emit('update:showGlossary', !showGlossary)"
            >
              术语
            </NButton>
          </template>
          术语列表（本书编辑期参考）
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              :type="showAi ? 'primary' : 'default'"
              @click="emit('update:showAi', !showAi)"
            >
              AI
            </NButton>
          </template>
          AI 助手（后续接入）
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              :type="showHistory ? 'primary' : 'default'"
              @click="emit('update:showHistory', !showHistory)"
            >
              历史
            </NButton>
          </template>
          查询历史（后续接入）
        </NTooltip>
      </NButtonGroup>

      <TypographySettings />
    </div>
  </header>
</template>

<style scoped>
.project-topbar {
  height: 78px;
  border-bottom: 1px solid var(--r-border, #30332f);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 0 20px;
  background: var(--r-bar-bg, #171918);
}
.pt-left,
.pt-right {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.pt-right {
  flex-shrink: 0;
}
.back-button {
  width: 44px;
  height: 44px;
  color: var(--r-text-strong, #f1efe7);
  font-size: 24px;
  line-height: 1;
}
.pt-title {
  max-width: 320px;
  overflow: hidden;
  font-size: 18px;
  line-height: 1.25;
  color: var(--r-text-strong, #f1efe7);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chapter-select {
  width: 200px;
  flex: none;
}
.pt-status {
  font-size: 12px;
  color: var(--r-text-faint, #8f8c84);
  white-space: nowrap;
}
.pt-status--dirty {
  color: #d98c5f;
}
</style>
