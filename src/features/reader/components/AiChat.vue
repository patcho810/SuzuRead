<script setup lang="ts">
// AI 对话：气泡流 + 提问框。消费上层传入的 messages，提问经 ask 事件回抛。
// 目前是 mock 数据（W3）；W4 换成真流式时本组件不用动，只改 useReaderConversation。
import { ref } from "vue";
import { X } from "@lucide/vue";
import type { ChatMessage } from "../composables/useReaderConversation";

defineProps<{
  messages: ChatMessage[];
}>();

const emit = defineEmits<{
  (e: "ask", text: string): void;
  (e: "close"): void;
}>();

const draft = ref("");

function submit() {
  const text = draft.value.trim();
  if (!text) {
    return;
  }
  emit("ask", text);
  draft.value = "";
}
</script>

<template>
  <section class="ai-chat">
    <header class="panel-title">
      <div>
        <strong>AI 提问</strong>
        <span>句子解释与自由提问</span>
      </div>
      <button type="button" aria-label="关闭 AI 面板" @click="emit('close')">
        <X :size="16" />
      </button>
    </header>
    <div class="chat-stream">
      <div
        v-for="item in messages"
        :key="item.id"
        class="bubble"
        :class="`bubble--${item.role}`"
      >
        {{ item.text }}
      </div>
    </div>
    <form class="ask-box" @submit.prevent="submit">
      <input v-model="draft" placeholder="针对这段提问..." />
      <button type="submit" aria-label="发送问题">→</button>
    </form>
  </section>
</template>

<style scoped>
.ai-chat {
  min-height: 0;
  padding: 18px;
  display: flex;
  flex-direction: column;
}

.panel-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 14px;
}

.panel-title div {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 2px;
}

.panel-title strong {
  color: var(--r-text, #f3f1ea);
  font-size: 14px;
}

.panel-title span {
  color: var(--r-text-faint, #9f9d96);
  font-size: 11px;
}

.panel-title button {
  display: grid;
  width: 30px;
  height: 30px;
  flex: 0 0 auto;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 8px;
  color: var(--r-text-faint, #9f9d96);
  background: transparent;
  cursor: pointer;
}

.panel-title button:hover,
.panel-title button:focus-visible {
  border-color: var(--r-border, #30332f);
  color: var(--r-text, #f3f1ea);
  outline: none;
}

.chat-stream {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-right: 2px;
}

.bubble {
  max-width: 88%;
  border-radius: 13px;
  padding: 11px 14px;
  font-size: 15px;
  line-height: 1.55;
}

.bubble--user {
  align-self: flex-end;
  background: var(--r-bubble-user-bg, #2d2d2a);
  color: var(--r-text, #f3f1ea);
}

.bubble--assistant {
  align-self: flex-start;
  background: var(--r-bubble-ai-bg, #251b5b);
  color: var(--r-bubble-ai-text, #d8d0ff);
}

.ask-box {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 42px;
  gap: 8px;
  margin-top: 12px;
}

.ask-box input,
.ask-box button {
  border: 1px solid var(--r-input-border, #505148);
  color: var(--r-text, #f3f1ea);
  background: var(--r-input-bg, #262824);
}

.ask-box input {
  min-width: 0;
  height: 40px;
  border-radius: 8px;
  padding: 0 12px;
  font-size: 14px;
}

.ask-box input:focus {
  border-color: var(--r-accent, #8577e8);
  outline: none;
}

.ask-box button {
  border-radius: 10px;
  font-size: 20px;
  cursor: pointer;
}

.ask-box button:active,
.panel-title button:active {
  transform: translateY(1px);
}
</style>
