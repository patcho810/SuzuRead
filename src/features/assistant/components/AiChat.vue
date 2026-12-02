<script setup lang="ts">
// AI 对话面板：气泡流 + 当前句卡片 + 提问框。状态全部来自上层的对话 composable
// （翻译页 useAssistantConversation、阅读页 useReadingConversation），
// 本组件只负责展示与把操作经事件回抛。回答用 RichText 渲染安全 Markdown 子集。
import { computed, nextTick, onMounted, reactive, ref, watch } from "vue";
import {
  ArrowUp,
  ChevronRight,
  GitCompareArrows,
  RotateCcw,
  Sparkles,
  Square,
  Trash2,
  X,
} from "@lucide/vue";
import { MAX_QUESTION_CHARS } from "../composables/useAssistantConversation";
import type { AiAvailability } from "../composables/useChatStream";
import type { AssistantMessage, ChatMessage } from "../model/chatRequest";
import RichText from "./RichText.vue";

const props = withDefaults(
  defineProps<{
    messages: ChatMessage<unknown>[];
    availability: AiAvailability;
    busy: boolean;
    canAsk: boolean;
    focus?: { text: string } | null;
    focusActionLabel?: string;
    emptyHint?: string;
    closable?: boolean;
    /** 已压缩轮次折叠条上的章节名。 */
    chapterLabel?: (chapterFile: string) => string;
    /** 回答里的【译文】建议能否拿去对比（书有可编辑的译文时）。 */
    canCompare?: boolean;
  }>(),
  {
    focus: null,
    focusActionLabel: "解析这句",
    emptyHint: "点击正文里的句子设为当前句，再点「解析这句」；也可以直接输入问题。",
    closable: true,
    chapterLabel: (chapterFile: string) => chapterFile,
    canCompare: false,
  },
);

const emit = defineEmits<{
  /** 点了回答里的段落引用：跳到提问时那一章的这一段。 */
  (e: "cite", blockId: string, chapterFile: string): void;
  /** 回答带着【译文】建议：到那一句的译文框上对比。 */
  (e: "compare", reply: AssistantMessage): void;
  (e: "ask", text: string): void;
  (e: "ask-focus"): void;
  (e: "clear-focus"): void;
  (e: "stop"): void;
  (e: "retry"): void;
  (e: "clear"): void;
  (e: "close"): void;
  (e: "open-settings"): void;
}>();

const draft = ref("");
const streamEl = ref<HTMLElement | null>(null);
/** 用户是否停留在底部附近；翻看上文时不强行滚动。 */
const pinned = ref(true);

const lastMessage = computed(() => props.messages[props.messages.length - 1]);

type FoldRow = { kind: "fold"; key: string; label: string; turns: number; open: boolean };
type Row = FoldRow | { kind: "message"; key: number; item: ChatMessage<unknown> };

/** 展开了的折叠条，按它第一条消息的 id 记。 */
const openFolds = reactive(new Set<string>());

/** 已整理进记忆的轮次，同一章连续的几轮折叠成一条，可以展开往回翻。 */
const rows = computed(() => {
  const result: Row[] = [];
  let fold: FoldRow | null = null;
  let foldChapter = "";
  props.messages.forEach((item, index) => {
    const reply = item.role === "user" ? props.messages[index + 1] : item;
    if (reply?.role !== "assistant" || !reply.compressed) {
      fold = null;
      result.push({ kind: "message", key: item.id, item });
      return;
    }
    const chapter = reply.chapterFile ?? "";
    if (!fold || foldChapter !== chapter) {
      const key = `fold-${item.id}`;
      const label = props.chapterLabel(chapter);
      fold = { kind: "fold", key, label, turns: 0, open: openFolds.has(key) };
      foldChapter = chapter;
      result.push(fold);
    }
    if (item.role === "user") fold.turns += 1;
    if (fold.open) result.push({ kind: "message", key: item.id, item });
  });
  return result;
});

function toggleFold(key: string) {
  if (!openFolds.delete(key)) openFolds.add(key);
}
const canRetry = computed(
  () =>
    !props.busy &&
    lastMessage.value?.role === "assistant" &&
    (lastMessage.value.status === "error" || lastMessage.value.status === "cancelled"),
);
const canSend = computed(() => props.canAsk && draft.value.trim().length > 0);
const placeholder = computed(() =>
  props.focus ? "针对当前句提问，按回车发送..." : "输入问题，按回车发送...",
);

// 回答进行中按回车不做任何事（不打断、也不抢发），停止只走停止按钮。
function submit() {
  const text = draft.value.trim();
  if (props.busy || !text || !props.canAsk) return;
  emit("ask", text);
  draft.value = "";
}

function onCite(item: ChatMessage<unknown>, blockId: string) {
  if (item.role === "assistant" && item.chapterFile) emit("cite", blockId, item.chapterFile);
}

function onScroll() {
  const el = streamEl.value;
  if (!el) return;
  pinned.value = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
}

function scrollToBottom() {
  const el = streamEl.value;
  if (el) el.scrollTop = el.scrollHeight;
}

// 新消息或流式增量到达时，若停留在底部就跟随滚动。
watch(
  () => {
    const last = lastMessage.value;
    return [
      props.messages.length,
      last?.text.length ?? 0,
      last?.role === "assistant" && last.status,
    ];
  },
  async (_, previous) => {
    const grew = !previous || previous[0] !== props.messages.length;
    if (grew) pinned.value = true;
    if (!pinned.value) return;
    await nextTick();
    scrollToBottom();
  },
);

onMounted(scrollToBottom);
</script>

<template>
  <section class="ai-chat">
    <header class="panel-title">
      <div class="panel-title__info">
        <div class="panel-title__badge">
          <span class="ai-dot" :class="{ 'ai-dot--busy': busy }" />
          <strong>AI 伴读与分析</strong>
        </div>
        <span class="panel-title__sub">语法拆解、词义辨析与自由问答</span>
      </div>
      <div class="panel-title__actions">
        <button
          v-if="messages.length"
          type="button"
          class="icon-btn"
          aria-label="清空对话"
          title="清空对话"
          @click="emit('clear')"
        >
          <Trash2 :size="15" />
        </button>
        <button
          v-if="closable"
          type="button"
          class="icon-btn"
          aria-label="关闭 AI 面板"
          @click="emit('close')"
        >
          <X :size="16" />
        </button>
      </div>
    </header>

    <div v-if="availability === 'unconfigured'" class="setup-notice">
      <span>尚未配置 AI 服务，填写 Base URL、模型和 API Key 后即可使用。</span>
      <button type="button" @click="emit('open-settings')">前往设置</button>
    </div>

    <div ref="streamEl" class="chat-stream" @scroll.passive="onScroll">
      <div v-if="!messages.length" class="chat-empty">
        <Sparkles :size="18" />
        <p>{{ emptyHint }}</p>
      </div>

      <template v-for="row in rows" :key="row.key">
        <button
          v-if="row.kind === 'fold'"
          type="button"
          class="fold-bar"
          :aria-expanded="row.open"
          @click="toggleFold(row.key)"
        >
          <ChevronRight :size="13" class="fold-bar__icon" :class="{ 'is-open': row.open }" />
          {{ row.label }} · 已整理进记忆 · {{ row.turns }} 轮
        </button>
        <div v-else-if="row.item.role === 'user'" class="bubble bubble--user">
          <div class="bubble-content">{{ row.item.text }}</div>
          <blockquote v-if="row.item.quote" class="bubble-quote">{{ row.item.quote }}</blockquote>
        </div>

        <div
          v-else
          class="bubble bubble--assistant"
          :class="{ 'bubble--error': row.item.status === 'error' }"
          :aria-busy="row.item.status === 'pending' || row.item.status === 'streaming'"
        >
          <div
            v-if="row.item.status === 'pending'"
            class="typing"
            role="status"
            aria-label="正在思考"
          >
            <span /><span /><span />
          </div>
          <RichText
            v-if="row.item.text"
            :text="row.item.text"
            :refs="row.item.refs"
            @cite="(blockId: string) => onCite(row.item, blockId)"
          />
          <p v-if="row.item.status === 'error'" class="bubble-note bubble-note--error">
            {{ row.item.error }}
          </p>
          <p v-else-if="row.item.status === 'cancelled'" class="bubble-note">已停止</p>
          <p
            v-else-if="row.item.status === 'done' && row.item.finishReason === 'length'"
            class="bubble-note"
          >
            回答达到长度上限，可能不完整。
          </p>
          <button
            v-if="canCompare && row.item.status === 'done' && row.item.suggestion"
            type="button"
            class="compare-btn"
            title="在那一句的译文框上与当前译文对比"
            @click="emit('compare', row.item)"
          >
            <GitCompareArrows :size="13" />对比
          </button>
        </div>
      </template>

      <button v-if="canRetry" type="button" class="retry-btn" @click="emit('retry')">
        <RotateCcw :size="13" />重新回答
      </button>
    </div>

    <div v-if="focus" class="focus-card">
      <div class="focus-card__head">
        <span>当前句</span>
        <button type="button" aria-label="取消当前句" @click="emit('clear-focus')">
          <X :size="13" />
        </button>
      </div>
      <p class="focus-card__text">{{ focus.text }}</p>
      <button
        type="button"
        class="focus-card__action"
        :disabled="!canAsk || busy"
        @click="emit('ask-focus')"
      >
        <Sparkles :size="13" />{{ focusActionLabel }}
      </button>
    </div>

    <form class="ask-box" @submit.prevent="submit">
      <input
        v-model="draft"
        :placeholder="placeholder"
        :maxlength="MAX_QUESTION_CHARS"
        :disabled="!canAsk"
      />
      <button
        v-if="busy"
        type="button"
        class="is-stop"
        aria-label="停止回答"
        title="停止回答"
        @click="emit('stop')"
      >
        <Square :size="13" fill="currentColor" />
      </button>
      <button v-else type="submit" aria-label="发送问题" :disabled="!canSend">
        <ArrowUp :size="16" />
      </button>
    </form>
  </section>
</template>

<style scoped>
.ai-chat {
  min-height: 0;
  padding: 16px;
  display: flex;
  flex-direction: column;
}

.panel-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--r-border);
  margin-bottom: 12px;
}

.panel-title__info {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.panel-title__badge {
  display: flex;
  align-items: center;
  gap: 6px;
}

.panel-title__actions {
  display: flex;
  gap: 2px;
}

.ai-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--r-accent);
  box-shadow: 0 0 8px var(--r-accent);
}

.ai-dot--busy {
  animation: dot-pulse 1s ease-in-out infinite alternate;
}

@keyframes dot-pulse {
  to {
    opacity: 0.35;
  }
}

.panel-title strong {
  color: var(--r-text);
  font-size: 13.5px;
  font-weight: 650;
}

.panel-title__sub {
  color: var(--r-text-dim);
  font-size: 11px;
}

.icon-btn {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: var(--r-text-faint);
  background: transparent;
  cursor: pointer;
  transition: all var(--transition-base);
}

.icon-btn:hover {
  color: var(--r-text);
  background: var(--r-bubble-user-bg);
}

.setup-notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 12px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 9px 12px;
  color: var(--r-text-dim);
  background: var(--r-chip-bg);
  font-size: 12px;
  line-height: 1.5;
}

.setup-notice button {
  flex: 0 0 auto;
  border: 0;
  padding: 0;
  color: var(--r-accent);
  background: transparent;
  font-weight: 600;
  cursor: pointer;
}

.chat-stream {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 4px 2px;
}

.chat-empty {
  margin: auto 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 24px 12px;
  color: var(--r-text-dim);
  text-align: center;
}

.chat-empty p {
  max-width: 24em;
  margin: 0;
  font-size: 12px;
  line-height: 1.7;
  text-wrap: balance;
}

.bubble {
  max-width: 90%;
  border-radius: var(--radius-md);
  padding: 10px 14px;
  font-size: 13.5px;
  line-height: 1.6;
  box-shadow: var(--shadow-sm);
}

.bubble--user {
  align-self: flex-end;
  background: var(--r-bubble-user-bg);
  color: var(--r-text);
  border-bottom-right-radius: var(--radius-xs);
}

.bubble--assistant {
  align-self: flex-start;
  min-width: 56px;
  background: var(--r-bubble-ai-bg);
  color: var(--r-bubble-ai-text);
  border-bottom-left-radius: var(--radius-xs);
  border: 1px solid var(--r-border);
}

.bubble--error {
  border-color: color-mix(in srgb, var(--danger) 40%, transparent);
}

.bubble-content {
  white-space: pre-wrap;
  word-break: break-word;
}

.bubble-quote {
  margin: 6px 0 0;
  border-left: 2px solid var(--r-accent);
  padding-left: 8px;
  color: var(--r-text-dim);
  font-family: var(--font-reader);
  font-size: 12px;
  line-height: 1.55;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.bubble-note {
  margin: 6px 0 0;
  color: var(--r-text-faint);
  font-size: 11.5px;
}

.bubble-note--error {
  color: var(--danger);
  word-break: break-word;
}

.typing {
  display: flex;
  gap: 4px;
  padding: 4px 0;
}

.typing span {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  opacity: 0.35;
  animation: typing-bounce 1s ease-in-out infinite;
}

.typing span:nth-child(2) {
  animation-delay: 0.15s;
}

.typing span:nth-child(3) {
  animation-delay: 0.3s;
}

@keyframes typing-bounce {
  50% {
    opacity: 0.9;
    transform: translateY(-2px);
  }
}

.fold-bar {
  align-self: stretch;
  display: flex;
  align-items: center;
  gap: 4px;
  border: 1px dashed var(--r-border);
  border-radius: var(--radius-sm);
  padding: 5px 8px;
  color: var(--r-text-faint);
  background: transparent;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.fold-bar:hover {
  color: var(--r-text-dim);
}

.fold-bar__icon {
  flex: none;
  transition: transform var(--transition-base);
}

.fold-bar__icon.is-open {
  transform: rotate(90deg);
}

.compare-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-top: 8px;
  border: 1px solid color-mix(in srgb, var(--r-accent) 35%, transparent);
  border-radius: var(--radius-sm);
  padding: 3px 9px;
  color: var(--r-accent);
  background: transparent;
  font-size: 12px;
  cursor: pointer;
}

.compare-btn:hover {
  background: color-mix(in srgb, var(--r-accent) 10%, transparent);
}

.retry-btn {
  align-self: flex-start;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: 1px solid var(--r-border);
  border-radius: var(--radius-sm);
  padding: 5px 10px;
  color: var(--r-text-dim);
  background: transparent;
  font-size: 12px;
  cursor: pointer;
  transition: all var(--transition-base);
}

.retry-btn:hover {
  border-color: var(--r-accent);
  color: var(--r-accent);
}

.focus-card {
  margin-top: 12px;
  border: 1px solid var(--r-border);
  border-left: 3px solid var(--r-accent);
  border-radius: var(--radius-sm);
  padding: 8px 10px 10px;
  background: var(--r-input-bg);
}

.focus-card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--r-text-faint);
  font-size: 11px;
}

.focus-card__head button {
  display: grid;
  width: 20px;
  height: 20px;
  place-items: center;
  border: 0;
  border-radius: var(--radius-xs);
  color: inherit;
  background: transparent;
  cursor: pointer;
}

.focus-card__head button:hover {
  color: var(--r-text);
}

.focus-card__text {
  margin: 4px 0 8px;
  color: var(--r-text);
  font-family: var(--font-reader);
  font-size: 13px;
  line-height: 1.55;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.focus-card__action {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: 0;
  border-radius: var(--radius-sm);
  padding: 5px 11px;
  color: var(--on-accent);
  background: var(--r-accent);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all var(--transition-base);
}

.focus-card__action:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.focus-card__action:not(:disabled):hover {
  filter: brightness(1.08);
}

.ask-box {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 36px;
  gap: 8px;
  margin-top: 12px;
}

.ask-box input {
  min-width: 0;
  height: 38px;
  border: 1px solid var(--r-input-border);
  border-radius: var(--radius-sm);
  padding: 0 12px;
  font-size: 13px;
  color: var(--r-text);
  background: var(--r-input-bg);
  transition: border-color var(--transition-base);
}

.ask-box input::placeholder {
  color: var(--r-text-faint);
}

.ask-box input:focus {
  border-color: var(--r-accent);
  outline: none;
}

.ask-box input:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.ask-box button {
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-sm);
  background: var(--r-accent);
  color: var(--on-accent);
  cursor: pointer;
  transition: all var(--transition-base);
}

.ask-box button.is-stop {
  color: var(--r-text);
  background: var(--r-bubble-user-bg);
}

/* A flat neutral reads as "nothing to send yet" better than a washed-out accent. */
.ask-box button:disabled {
  color: var(--r-text-faint);
  background: var(--r-bubble-user-bg);
  cursor: not-allowed;
}

.ask-box button:not(:disabled):hover {
  filter: brightness(1.1);
}

.ask-box button:not(:disabled):active {
  transform: scale(0.95);
}

@media (prefers-reduced-motion: reduce) {
  .ai-dot--busy,
  .typing span {
    animation: none;
  }
}
</style>
