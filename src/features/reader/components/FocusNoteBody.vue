<script setup lang="ts">
// 焦点译文框的内容：页边与底部两种外壳共用。只读时照旧显示译文；
// 可编辑时点一下变成文本框。草稿放在父层（阅读页），外壳切换、组件卸载都不会丢。
// 有待处理的 AI 建议时显示与当前译文的对比，由读者接受、放弃，或点建议改过再提交。
import { computed, nextTick, ref, watch } from "vue";
import { Sparkles } from "@lucide/vue";
import type { FocusTranslation } from "../model/focusNavigation";
import type { DiffPart } from "../model/suggestion";

export interface NoteDraft {
  key: number;
  text: string;
}

const props = withDefaults(
  defineProps<{
    translation: FocusTranslation;
    /** The focus maps to one sentence whose translation can be edited. */
    editable?: boolean;
    draft?: NoteDraft | null;
    /** Shown under a read-only translation, e.g. how to reach an editable sentence. */
    hint?: string | null;
    /** A pending AI suggestion, compared with the current translation. */
    suggestion?: DiffPart[] | null;
    /** Offer the「AI 建议」button on an editable translation. */
    canImprove?: boolean;
  }>(),
  { editable: false, draft: null, hint: null, suggestion: null, canImprove: false },
);
const emit = defineEmits<{
  (event: "start"): void;
  (event: "input", text: string): void;
  /** `next`: Enter, move on to the next sentence; otherwise the editor lost focus. */
  (event: "commit", key: number, next: boolean): void;
  (event: "cancel", key: number): void;
  (event: "improve"): void;
  (event: "accept"): void;
  (event: "discard"): void;
  /** Clicked the suggested text: edit it, starting from the suggestion. */
  (event: "edit-suggestion"): void;
}>();

const unchanged = computed(() => props.suggestion?.every((part) => part.kind === "same") ?? false);

const editor = ref<HTMLTextAreaElement | null>(null);

function fit() {
  const el = editor.value;
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${el.scrollHeight}px`;
}

watch(
  () => props.draft?.key,
  async (key) => {
    if (key === undefined) return;
    await nextTick();
    const el = editor.value;
    if (!el) return;
    fit();
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
  },
  { immediate: true },
);

function onInput(event: Event) {
  emit("input", (event.target as HTMLTextAreaElement).value);
  fit();
}

function onKeydown(event: KeyboardEvent) {
  const draft = props.draft;
  if (!draft || event.isComposing) return;
  if (event.key === "Enter" && !event.shiftKey) {
    event.preventDefault();
    emit("commit", draft.key, true);
  } else if (event.key === "Escape") {
    event.preventDefault();
    emit("cancel", draft.key);
  }
}

function onBlur() {
  if (props.draft) emit("commit", props.draft.key, false);
}
</script>

<template>
  <span v-if="translation.sentencePosition" class="focus-note__meta">
    {{ translation.sentencePosition.index }} / {{ translation.sentencePosition.total }}
  </span>
  <textarea
    v-if="draft"
    ref="editor"
    class="focus-note__editor"
    :value="draft.text"
    rows="1"
    aria-label="编辑译文"
    placeholder="输入译文"
    @input="onInput"
    @keydown="onKeydown"
    @blur="onBlur"
  />
  <div v-else-if="suggestion" class="focus-note__compare">
    <p
      class="focus-note__diff"
      role="button"
      tabindex="0"
      title="点击在建议的基础上修改"
      @click="emit('edit-suggestion')"
      @keydown.enter.prevent="emit('edit-suggestion')"
    >
      <template v-for="(part, index) in suggestion" :key="index">
        <del v-if="part.kind === 'del'" class="diff-del">{{ part.text }}</del>
        <ins v-else-if="part.kind === 'ins'" class="diff-ins">{{ part.text }}</ins>
        <template v-else>{{ part.text }}</template>
      </template>
    </p>
    <div class="focus-note__compare-bar">
      <span class="focus-note__compare-label">
        <Sparkles :size="12" />{{ unchanged ? "AI 建议与当前译文相同" : "AI 建议" }}
      </span>
      <button
        v-if="!unchanged"
        type="button"
        class="focus-note__compare-accept"
        title="接受建议（Ctrl+Enter）"
        @click="emit('accept')"
      >
        接受
      </button>
      <button type="button" title="放弃建议（Esc）" @click="emit('discard')">
        {{ unchanged ? "关闭" : "放弃" }}
      </button>
    </div>
  </div>
  <div v-else-if="editable" class="focus-note__edit-area">
    <div
      class="focus-note__editable"
      role="button"
      tabindex="0"
      title="点击编辑译文"
      @click="emit('start')"
      @keydown.enter.prevent="emit('start')"
    >
      <template v-if="translation.lines.length">
        <p
          v-for="(line, index) in translation.lines"
          :key="index"
          :class="{ 'focus-note__heading': translation.isHeading }"
        >
          {{ line }}
        </p>
      </template>
      <p v-else class="focus-note__empty">点这里输入译文</p>
    </div>
    <button
      v-if="canImprove"
      type="button"
      class="focus-note__improve"
      aria-label="AI 建议"
      title="请 AI 改进这句译文"
      @click="emit('improve')"
    >
      <Sparkles :size="13" />
    </button>
  </div>
  <template v-else>
    <template v-if="translation.lines.length">
      <p
        v-for="(line, index) in translation.lines"
        :key="index"
        :class="{ 'focus-note__heading': translation.isHeading }"
      >
        {{ line }}
      </p>
    </template>
    <p v-else class="focus-note__empty">暂无译文</p>
    <p v-if="hint" class="focus-note__hint">{{ hint }}</p>
  </template>
</template>

<style scoped>
p {
  margin: 0;
  white-space: break-spaces;
  overflow-wrap: anywhere;
}
p + p {
  margin-top: 0.45em;
}
.focus-note__meta {
  display: inline-block;
  margin-bottom: 6px;
  color: var(--r-text-faint);
  font: 11px/1 var(--font-ui);
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.04em;
}
.focus-note__heading {
  color: var(--r-text);
  font-weight: 550;
  letter-spacing: 0.04em;
}
.focus-note__empty,
.focus-note__hint {
  color: var(--r-text-faint);
  font-family: var(--font-ui);
  font-size: 13px;
}
.focus-note__editable {
  margin: -4px -8px;
  border-radius: var(--radius-xs);
  padding: 4px 8px;
  cursor: text;
  transition: background var(--transition-base);
}
.focus-note__editable:hover,
.focus-note__editable:focus-visible {
  background: color-mix(in srgb, var(--r-accent) 7%, transparent);
  outline: none;
}
.focus-note__edit-area {
  position: relative;
}
.focus-note__improve {
  position: absolute;
  top: -10px;
  right: -12px;
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-full);
  padding: 0;
  color: var(--r-accent);
  background: var(--r-panel-bg);
  cursor: pointer;
  opacity: 0;
  transition: opacity var(--transition-base);
}
.focus-note__edit-area:hover .focus-note__improve,
.focus-note__edit-area:focus-within .focus-note__improve {
  opacity: 1;
}
.focus-note__diff {
  margin: -4px -8px;
  border-radius: var(--radius-xs);
  padding: 4px 8px;
  cursor: text;
}
.focus-note__diff:hover,
.focus-note__diff:focus-visible {
  background: color-mix(in srgb, var(--r-accent) 7%, transparent);
  outline: none;
}
.diff-del {
  border-radius: 2px;
  color: var(--diff-del-text);
  background: var(--diff-del-bg);
  text-decoration: line-through;
  text-decoration-thickness: 1px;
}
.diff-ins {
  border-radius: 2px;
  color: var(--diff-ins-text);
  background: var(--diff-ins-bg);
  text-decoration: underline;
  text-decoration-thickness: 1px;
  text-underline-offset: 0.2em;
}
.focus-note__compare-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  font: 12px/1 var(--font-ui);
}
.focus-note__compare-label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-right: auto;
  color: var(--r-text-faint);
}
.focus-note__compare-bar button {
  border: 1px solid var(--r-border);
  border-radius: var(--radius-xs);
  padding: 4px 10px;
  color: var(--r-text-dim);
  background: transparent;
  font: inherit;
  cursor: pointer;
}
.focus-note__compare-bar .focus-note__compare-accept {
  border-color: var(--r-accent);
  color: var(--r-accent);
}
.focus-note__compare-bar button:hover {
  background: color-mix(in srgb, var(--r-accent) 9%, transparent);
}
.focus-note__editor {
  display: block;
  box-sizing: border-box;
  width: calc(100% + 16px);
  margin: -4px -8px;
  border: 1px solid color-mix(in srgb, var(--r-accent) 38%, transparent);
  border-radius: var(--radius-xs);
  padding: 4px 8px;
  color: var(--r-text-strong);
  background: color-mix(in srgb, var(--r-bg) 85%, var(--r-panel-bg));
  font: inherit;
  letter-spacing: inherit;
  resize: none;
  overflow: hidden;
}
.focus-note__editor:focus {
  outline: none;
  border-color: color-mix(in srgb, var(--r-accent) 70%, transparent);
}
</style>
