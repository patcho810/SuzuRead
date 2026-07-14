<script setup lang="ts">
// 右侧面板容器：上半 AI 对话、下半查询历史。只做布局，事件透传给上层。
import AiChat from "./AiChat.vue";
import QueryHistory from "./QueryHistory.vue";
import type { ChatMessage, QueryItem } from "../composables/useReaderConversation";

defineProps<{
  messages: ChatMessage[];
  queryHistory: QueryItem[];
}>();

const emit = defineEmits<{
  (e: "ask", text: string): void;
}>();
</script>

<template>
  <aside class="ai-panel">
    <AiChat :messages="messages" @ask="emit('ask', $event)" />
    <QueryHistory :items="queryHistory" />
  </aside>
</template>

<style scoped>
.ai-panel {
  min-width: 0;
  display: grid;
  grid-template-rows: minmax(0, 1fr) 236px;
  background: var(--r-panel-bg, #181a19);
}

@media (max-width: 960px) {
  .ai-panel {
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr;
  }

  .ai-panel :deep(.ai-chat) {
    border-right: 1px solid var(--r-border, #30332f);
    border-bottom: 0;
  }
}

@media (max-width: 680px) {
  .ai-panel {
    grid-template-columns: 1fr;
    grid-template-rows: 1fr 220px;
  }
}
</style>
