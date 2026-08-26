<script setup lang="ts">
// 底栏校验面板：列出 issue（保存的宽松校验 + 导出前的成品质量校验），可折叠。
// 点一条 issue → 跳转（必要时切章）到对应句/块。issue 结构 = ValidationIssue（见 editor.ts）。
//
// issue 可能跨章（导出校验一次性扫全书回填）；每条带 chapterFile，点击时若不在当前章先切章。
import { computed } from "vue";
import { NButton, NButtonGroup, NTag, NCollapseTransition } from "naive-ui";
import type { ValidationIssue } from "../../../types/editor";

const props = defineProps<{
  issues: ValidationIssue[];
  currentChapterFile: string | null;
  /** 展开态（v-model:open）——父组件可在导出被拦时强制展开。 */
  open?: boolean;
}>();

const emit = defineEmits<{
  // 跳到某条 issue：先切到其所在章（若不同），再滚动定位到句/块。
  (e: "jump", issue: ValidationIssue): void;
  (e: "update:open", open: boolean): void;
}>();

// 展开态受控于父（v-model:open）：默认收起，父可强制展开（如导出被拦）。
const collapsed = computed(() => !props.open);
function toggle() {
  emit("update:open", collapsed.value);
}

// issue code → 中文标签 + 语气（error 挡导出 / warning 仅提示）。
const CODE_LABELS: Record<string, { label: string; kind: "error" | "warning" }> = {
  // 导出语义层（project_export_check）
  empty_sentence_text: { label: "空原文", kind: "error" },
  translated_but_empty: { label: "标记已译但译文空", kind: "error" },
  translation_stale: { label: "译文待复核", kind: "warning" },
  sentence_review_needed: { label: "句待复核", kind: "warning" },
  block_review_needed: { label: "块待复核", kind: "warning" },
  tokens_stale_conflict: { label: "分词失效冲突", kind: "error" },
  // 宽松保存校验（check_chapter_lenient）
  block_shape: { label: "块结构非法", kind: "error" },
  duplicate_sentence_id: { label: "重复句 id", kind: "error" },
};

function codeInfo(code: string) {
  return CODE_LABELS[code] ?? { label: code, kind: "warning" as const };
}

const errorCount = computed(
  () => props.issues.filter((i) => codeInfo(i.code).kind === "error").length,
);
const warningCount = computed(() => props.issues.length - errorCount.value);
</script>

<template>
  <footer class="validation-panel" :class="{ 'vp--open': !collapsed }">
    <button class="vp-head" type="button" @click="toggle">
      <span class="vp-caret">{{ collapsed ? "▸" : "▾" }}</span>
      <span class="vp-title">校验</span>
      <template v-if="issues.length">
        <NTag v-if="errorCount" size="tiny" type="error" :bordered="false"
          >{{ errorCount }} 阻断</NTag
        >
        <NTag v-if="warningCount" size="tiny" type="warning" :bordered="false"
          >{{ warningCount }} 提示</NTag
        >
      </template>
      <NTag v-else size="tiny" type="success" :bordered="false">无问题</NTag>
    </button>

    <NCollapseTransition :show="!collapsed">
      <div class="vp-body">
        <p v-if="issues.length === 0" class="vp-empty">当前无校验问题。</p>
        <ul v-else class="vp-list">
          <li
            v-for="(issue, idx) in issues"
            :key="`${issue.chapterFile}-${issue.blockId}-${issue.sentenceId ?? ''}-${issue.code}-${idx}`"
            class="vp-item"
            :class="`vp-item--${codeInfo(issue.code).kind}`"
          >
            <div class="vp-item-main">
              <NTag size="tiny" :type="codeInfo(issue.code).kind" :bordered="false">
                {{ codeInfo(issue.code).label }}
              </NTag>
              <span class="vp-msg">{{ issue.message }}</span>
            </div>
            <div class="vp-item-meta">
              <span
                v-if="issue.chapterFile !== currentChapterFile"
                class="vp-loc"
                title="该问题在其它章节"
              >
                {{ issue.chapterFile }}
              </span>
              <NButtonGroup size="tiny">
                <NButton quaternary @click="emit('jump', issue)">跳转</NButton>
              </NButtonGroup>
            </div>
          </li>
        </ul>
      </div>
    </NCollapseTransition>
  </footer>
</template>

<style scoped>
.validation-panel {
  border-top: 1px solid var(--r-border, #30332f);
  background: var(--r-bar-bg, #171918);
  flex-shrink: 0;
}
.vp-head {
  appearance: none;
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: transparent;
  border: none;
  color: var(--r-text-dim, #bebbb1);
  font-size: 13px;
  cursor: pointer;
  text-align: left;
}
.vp-head:hover {
  color: var(--r-text, #f3f1ea);
}
.vp-caret {
  font-size: 11px;
  color: var(--r-text-faint, #8f8c84);
}
.vp-title {
  font-weight: 600;
}
.vp-body {
  max-height: 30vh;
  overflow-y: auto;
  padding: 0 16px 12px;
}
.vp-empty {
  margin: 0;
  padding: 8px 0;
  color: var(--r-text-faint, #8f8c84);
  font-size: 13px;
}
.vp-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.vp-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 10px;
  border: 1px solid var(--r-border, #30332f);
  border-radius: 6px;
  background: color-mix(in srgb, var(--r-panel-bg, #181a19) 60%, transparent);
}
.vp-item--error {
  border-left: 3px solid #e88080;
}
.vp-item--warning {
  border-left: 3px solid #e0b070;
}
.vp-item-main {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.vp-msg {
  font-size: 13px;
  color: var(--r-text-dim, #bebbb1);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.vp-item-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.vp-loc {
  font-family: ui-monospace, monospace;
  font-size: 11px;
  color: var(--r-text-faint, #8f8c84);
}
</style>
