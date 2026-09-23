<script setup lang="ts">
// AI 对话：气泡流 + 提问框。消费上层传入的 messages，提问经 ask 事件回抛。
// 消息来源由 useAssistantConversation 隔离，本组件不关心 mock 或真实流式实现。
import { ref } from "vue";
import { X } from "@lucide/vue";
import type { ChatMessage } from "../composables/useAssistantConversation";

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
      <div class="panel-title__info">
        <div class="panel-title__badge">
          <span class="ai-dot" />
          <strong>AI 伴读与分析</strong>
        </div>
        <span class="panel-title__sub">语法拆解、词义辨析与自由问答</span>
      </div>
      <button type="button" aria-label="关闭 AI 面板" class="close-btn" @click="emit('close')">
        <X :size="16" />
      </button>
    </header>
    <div class="chat-stream">
      <div v-for="item in messages" :key="item.id" class="bubble" :class="`bubble--${item.role}`">
        <div class="bubble-content">{{ item.text }}</div>
      </div>
    </div>
    <form class="ask-box" @submit.prevent="submit">
      <input v-model="draft" placeholder="输入问题，按回车发送..." />
      <button type="submit" aria-label="发送问题" :disabled="!draft.trim()">
        <span>↑</span>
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

.ai-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--r-accent);
  box-shadow: 0 0 8px var(--r-accent);
}

.panel-title strong {
  color: var(--r-text);
  font-size: 13.5px;
  font-weight: 650;
}

.panel-title__sub {
  color: var(--r-text-faint);
  font-size: 11px;
}

.close-btn {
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

.close-btn:hover {
  color: var(--r-text);
  background: var(--r-bubble-user-bg);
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
  background: var(--r-bubble-ai-bg);
  color: var(--r-bubble-ai-text);
  border-bottom-left-radius: var(--radius-xs);
  border: 1px solid var(--r-border);
}

.bubble-content {
  white-space: pre-wrap;
  word-break: break-word;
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

.ask-box input:focus {
  border-color: var(--r-accent);
  outline: none;
}

.ask-box button {
  display: grid;
  place-items: center;
  border: 0;
  border-radius: var(--radius-sm);
  background: var(--r-accent);
  color: #ffffff;
  font-size: 16px;
  font-weight: 700;
  cursor: pointer;
  transition: all var(--transition-base);
}

.ask-box button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.ask-box button:not(:disabled):hover {
  filter: brightness(1.1);
}

.ask-box button:not(:disabled):active {
  transform: scale(0.95);
}
</style>
