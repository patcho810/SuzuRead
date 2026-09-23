<script setup lang="ts">
import { useRouter } from "vue-router";
import { useSettingsStore } from "../stores/settings";
import { useAppCommandsStore } from "../stores/appCommands";
import { useDesktopWindow } from "../composables/useDesktopWindow";
import type { PrimaryRouteName } from "../ui/appShell";
import AppMenuBar from "./titlebar/AppMenuBar.vue";
import WindowControlButtons from "./titlebar/WindowControlButtons.vue";
import BrandLogo from "./BrandLogo.vue";

const router = useRouter();
const settings = useSettingsStore();
const appCommands = useAppCommandsStore();
const desktopWindow = useDesktopWindow();

/** 标题栏只发布全局导入命令，具体文件选择和错误处理仍由书架页面负责。 */
async function importBooks() {
  appCommands.issue("import-books");
  if (router.currentRoute.value.name !== "library") await router.push({ name: "library" });
}

async function navigate(name: PrimaryRouteName, query?: Record<string, string>) {
  await router.push({ name, query });
}

function onDragDoubleClick(event: MouseEvent) {
  // 按钮上的双击不应冒泡成窗口最大化操作。
  if ((event.target as Element).closest("button")) return;
  void desktopWindow.toggleMaximize();
}
</script>

<template>
  <header class="titlebar" data-tauri-drag-region @dblclick="onDragDoubleClick">
    <div class="titlebar-brand" data-tauri-drag-region title="SuzuRead">
      <BrandLogo :size="22" />
    </div>
    <AppMenuBar
      :theme="settings.theme"
      @import-books="importBooks"
      @navigate="navigate"
      @toggle-theme="settings.toggleTheme"
    />
    <div class="drag-fill" data-tauri-drag-region />
    <WindowControlButtons
      :maximized="desktopWindow.isMaximized.value"
      @minimize="desktopWindow.minimize"
      @toggle-maximize="desktopWindow.toggleMaximize"
      @close="desktopWindow.close"
    />
  </header>
</template>

<style scoped>
.titlebar {
  position: relative;
  z-index: var(--z-titlebar);
  height: var(--titlebar-height);
  display: flex;
  align-items: stretch;
  color: var(--text);
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  user-select: none;
}

.titlebar-brand {
  width: var(--rail-width);
  display: flex;
  align-items: center;
  justify-content: center;
  border-right: 1px solid var(--border);
  flex-shrink: 0;
}

.drag-fill {
  flex: 1;
}

@media (max-width: 620px) {
  .titlebar-brand :deep(strong) {
    display: none;
  }
}
</style>
