<script setup lang="ts">
import { Maximize2, Minus, Square, X } from "@lucide/vue";
import { keepFocus } from "../../ui/keepFocus";

defineProps<{ maximized: boolean }>();
defineEmits<{ (event: "minimize" | "toggle-maximize" | "close"): void }>();
</script>

<template>
  <!-- 不进 Tab 顺序也不抢焦点，与系统标题栏一致（键盘关闭用 Alt+F4）。 -->
  <div class="window-controls" @mousedown="keepFocus">
    <button
      type="button"
      tabindex="-1"
      aria-label="最小化窗口"
      title="最小化"
      @click="$emit('minimize')"
    >
      <Minus :size="16" />
    </button>
    <button
      type="button"
      tabindex="-1"
      :aria-label="maximized ? '还原窗口' : '最大化窗口'"
      :title="maximized ? '还原' : '最大化'"
      @click="$emit('toggle-maximize')"
    >
      <Square v-if="!maximized" :size="13" />
      <Maximize2 v-else :size="14" />
    </button>
    <button
      type="button"
      tabindex="-1"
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

/* 按下反馈只缩图标：缩按钮本身会让屏幕边角处的指针落到按钮外，点击丢失。 */
.window-controls button:active svg {
  transform: scale(0.88);
}

.window-controls .window-close:hover {
  color: var(--on-accent);
  background: var(--danger);
}

.window-controls .window-close:active {
  background: color-mix(in srgb, var(--danger) 82%, black);
}
</style>
