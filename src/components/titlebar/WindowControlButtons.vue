<script setup lang="ts">
import { Maximize2, Minus, Square, X } from "@lucide/vue";

defineProps<{ maximized: boolean }>();
defineEmits<{ (event: "minimize" | "toggle-maximize" | "close"): void }>();
</script>

<template>
  <div class="window-controls">
    <button type="button" aria-label="最小化窗口" title="最小化" @click="$emit('minimize')">
      <Minus :size="16" />
    </button>
    <button
      type="button"
      :aria-label="maximized ? '还原窗口' : '最大化窗口'"
      :title="maximized ? '还原' : '最大化'"
      @click="$emit('toggle-maximize')"
    >
      <Square v-if="!maximized" :size="13" />
      <Maximize2 v-else :size="14" />
    </button>
    <button
      type="button"
      class="window-close"
      aria-label="关闭窗口"
      title="关闭"
      @click="$emit('close')"
    >
      <X :size="17" />
    </button>
  </div>
</template>

<style scoped>
.window-controls {
  display: flex;
  margin-left: auto;
}

.window-controls button {
  width: 46px;
  height: 100%;
  display: grid;
  place-items: center;
  border: 0;
  color: var(--text-muted);
  background: transparent;
  cursor: default;
  transition: all var(--transition-base);
}

.window-controls button:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.window-controls button:active {
  transform: scale(0.92);
}

.window-controls .window-close:hover {
  color: var(--on-accent);
  background: var(--danger);
}

.window-controls .window-close:active {
  background: color-mix(in srgb, var(--danger) 82%, black);
}
</style>
