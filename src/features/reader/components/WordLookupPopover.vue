<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, type CSSProperties } from "vue";
import { BookOpen, ExternalLink, Pencil, Settings, Sparkles, X } from "@lucide/vue";
import type { DictionaryLookupState } from "../composables/useDictionaryLookup";
import type { TokenAnchor } from "../types";
import type { BookTerm } from "../../../api/readings";
import DictionaryResults from "./DictionaryResults.vue";

const props = defineProps<{
  state: DictionaryLookupState;
  anchor: TokenAnchor;
  bookTerm?: BookTerm | null;
  canCorrect?: boolean;
}>();
const emit = defineEmits<{
  (e: "close"): void;
  (e: "settings"): void;
  /** 让 AI 结合所在句解释这个词。 */
  (e: "ask-ai"): void;
  (e: "correct-reading"): void;
}>();
const root = ref<HTMLElement | null>(null);
let listenerTimer: ReturnType<typeof setTimeout> | null = null;

const position = computed<CSSProperties>(() => {
  const width = Math.min(360, window.innerWidth - 24);
  const left = Math.max(12, Math.min(props.anchor.left, window.innerWidth - width - 12));
  const below = window.innerHeight - props.anchor.bottom;
  if (below >= 250 || below >= props.anchor.top) {
    return {
      width: `${width}px`,
      left: `${left}px`,
      top: `${props.anchor.bottom + 8}px`,
      maxHeight: `${Math.max(180, below - 20)}px`,
    };
  }
  return {
    width: `${width}px`,
    left: `${left}px`,
    bottom: `${window.innerHeight - props.anchor.top + 8}px`,
    maxHeight: `${Math.max(180, props.anchor.top - 20)}px`,
  };
});

function onPointerDown(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) emit("close");
}
function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

onMounted(() => {
  listenerTimer = setTimeout(
    () => document.addEventListener("pointerdown", onPointerDown, true),
    0,
  );
  document.addEventListener("keydown", onKeydown);
});
onBeforeUnmount(() => {
  if (listenerTimer) clearTimeout(listenerTimer);
  document.removeEventListener("pointerdown", onPointerDown, true);
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <Teleport to="body">
    <section ref="root" class="word-popover" :style="position" role="dialog" aria-label="词语释义">
      <header class="word-head">
        <div>
          <strong>{{ state.token?.surface ?? "词语查询" }}</strong>
          <span v-if="state.token?.phonetic">{{ state.token.phonetic }}</span>
        </div>
        <button type="button" aria-label="关闭释义" @click="emit('close')"><X :size="16" /></button>
      </header>

      <div class="word-body">
        <div v-if="bookTerm" class="book-term">
          <strong>本书词表</strong>
          <p v-if="bookTerm.gloss">{{ bookTerm.gloss }}</p>
          <p v-if="bookTerm.note">{{ bookTerm.note }}</p>
        </div>
        <div
          v-if="state.status === 'loading'"
          class="word-loading"
          role="status"
          aria-label="正在查询"
        >
          <span /><span /><span />
        </div>

        <div v-else-if="state.status === 'missing_dictionary'" class="word-state">
          <BookOpen :size="22" />
          <strong>尚未安装释义词典</strong>
          <p>安装离线释义资源后即可点词查询。</p>
          <button type="button" @click="emit('settings')">
            <Settings :size="14" />打开语言资源
          </button>
        </div>

        <div v-else-if="state.status === 'not_found'" class="word-state">
          <strong>词典未收录这个词</strong>
          <p>可以尝试点击其他词形，或点下方「问 AI」结合上下文解释。</p>
        </div>

        <div v-else-if="state.status === 'unsupported_language'" class="word-state">
          <strong>暂不支持这种语言</strong>
          <p>该语言尚未接入离线词典，可结合上下文询问 AI。</p>
        </div>

        <div v-else-if="state.status === 'error'" class="word-state word-state--error">
          <strong>查询失败</strong>
          <p>{{ state.error }}</p>
        </div>

        <div v-else class="lookup-result">
          <div class="token-meta">
            <span v-if="state.token?.lemma && state.token.lemma !== state.token.surface"
              >原形 {{ state.token.lemma }}</span
            >
            <span v-if="state.token?.pos">{{ state.token.pos }}</span>
          </div>
          <DictionaryResults :entries="state.entries" :source="state.source" />
        </div>
      </div>
      <footer>
        <span class="word-source"
          ><ExternalLink :size="12" /> {{ state.source ?? "离线词典" }}</span
        >
        <button
          v-if="state.token && state.sentence"
          type="button"
          class="ask-ai-btn"
          @click="emit('ask-ai')"
        >
          <Sparkles :size="12" />问 AI
        </button>
        <button
          v-if="canCorrect && state.token"
          type="button"
          class="ask-ai-btn"
          @click="emit('correct-reading')"
        >
          <Pencil :size="12" />修正读音
        </button>
      </footer>
    </section>
  </Teleport>
</template>

<style scoped>
.book-term {
  padding: 12px 0;
  margin-bottom: 10px;
  border-bottom: 1px solid var(--border);
  font-size: 12px;
}
.book-term strong {
  color: var(--accent);
}
.book-term p {
  margin: 6px 0 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.word-popover {
  position: fixed;
  z-index: var(--z-popover);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-lg);
  color: var(--text);
  background: var(--surface-raised);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  box-shadow: var(--shadow-float);
  animation: popover-appear 0.16s cubic-bezier(0.16, 1, 0.3, 1);
}

@keyframes popover-appear {
  from {
    opacity: 0;
    transform: scale(0.96) translateY(4px);
  }
  to {
    opacity: 1;
    transform: scale(1) translateY(0);
  }
}

.word-head {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px 12px;
  border-bottom: 1px solid var(--border);
}

.word-head > div {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px;
}

.word-head strong {
  font-family: var(--font-reader);
  font-size: 22px;
  font-weight: 700;
  color: var(--text);
}

.word-head span {
  color: var(--accent);
  font-size: 13px;
  font-weight: 600;
}

.word-head button {
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
  background: transparent;
  cursor: pointer;
  transition: all var(--transition-base);
}

.word-head button:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.word-body {
  min-height: 0;
  overflow: auto;
  padding: 14px 16px;
}

.word-loading {
  display: grid;
  gap: 10px;
  padding: 6px 0 16px;
}

.word-loading span {
  height: 12px;
  border-radius: var(--radius-xs);
  background: var(--surface-muted);
  animation: lookup-pulse 1.2s ease-in-out infinite alternate;
}

.word-loading span:first-child {
  width: 60%;
  height: 18px;
}

.word-loading span:last-child {
  width: 75%;
}

@keyframes lookup-pulse {
  to {
    opacity: 0.4;
  }
}

.word-state {
  min-height: 140px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
}

.word-state strong {
  margin-top: 8px;
  font-size: 14px;
  color: var(--text);
}

.word-state p {
  max-width: 28ch;
  margin: 6px 0 14px;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.6;
}

.word-state button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px 12px;
  color: var(--accent);
  background: var(--accent-soft);
  font-size: 12px;
  font-weight: 550;
  cursor: pointer;
  transition: all var(--transition-base);
}

.word-state button:hover {
  background: var(--accent);
  color: #ffffff;
}

.word-state--error p {
  color: var(--danger);
}

.token-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 12px;
}

.token-meta span,
.entry em {
  border-radius: var(--radius-xs);
  padding: 2px 7px;
  color: var(--accent);
  background: var(--accent-soft);
  font: 10.5px var(--font-label);
  font-weight: 600;
  font-style: normal;
}

.entry {
  padding: 12px 0;
  border-top: 1px solid var(--border);
}

.entry:first-child {
  border-top: 0;
  padding-top: 0;
}

.entry header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.entry header div {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px;
}

.entry header strong {
  font-family: var(--font-reader);
  font-size: 15.5px;
  font-weight: 650;
  color: var(--text);
}

.entry header span {
  color: var(--accent);
  font-size: 12px;
  font-weight: 550;
}

.entry ol {
  margin: 8px 0 0;
  padding-left: 18px;
}

.entry li + li {
  margin-top: 8px;
}

.entry small {
  color: var(--text-faint);
  font-size: 10.5px;
  font-weight: 500;
  display: block;
  margin-bottom: 2px;
}

.entry p {
  margin: 2px 0;
  color: var(--text);
  font-size: 12.5px;
  line-height: 1.55;
}

.entry p span {
  color: var(--text-faint);
  font-size: 10px;
  margin-left: 4px;
}

.word-popover footer {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  border-top: 1px solid var(--border);
  padding: 8px 16px;
  color: var(--text-faint);
  font: 10px var(--font-label);
  background: var(--surface);
}

.word-source {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
}

.ask-ai-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px 10px;
  color: var(--accent);
  background: var(--accent-soft);
  font: 600 11.5px var(--font-ui);
  cursor: pointer;
  transition: all var(--transition-base);
}

.ask-ai-btn:hover {
  color: #ffffff;
  background: var(--accent);
}

@media (prefers-reduced-motion: reduce) {
  .word-loading span {
    animation: none;
  }
  .word-popover {
    animation: none;
  }
}
</style>
