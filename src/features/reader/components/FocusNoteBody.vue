<script setup lang="ts">
// 焦点译文框的内容：页边与底部两种外壳共用。只读时照旧显示译文；
// 可编辑时点一下变成文本框。草稿放在父层（阅读页），外壳切换、组件卸载都不会丢。
import { nextTick, ref, watch } from "vue";
import type { FocusTranslation } from "../model/focusNavigation";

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
  }>(),
  { editable: false, draft: null, hint: null },
);
const emit = defineEmits<{
  (event: "start"): void;
  (event: "input", text: string): void;
  /** `next`: Enter, move on to the next sentence; otherwise the editor lost focus. */
  (event: "commit", key: number, next: boolean): void;
  (event: "cancel", key: number): void;
}>();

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
  <div
    v-else-if="editable"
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
