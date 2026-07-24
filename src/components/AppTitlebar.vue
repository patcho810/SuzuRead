<script setup lang="ts">
/**
 * 应用顶部无边框标题栏组件 (App Titlebar)
 * 包含品牌标志、菜单下拉选项、窗口拖拽区及原生窗口控制按钮 (最小化/最大化/关闭)
 */
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Maximize2, Minus, Moon, Square, Sun, X } from "@lucide/vue";
import { useSettingsStore } from "../stores/settings";
import { useAppCommandsStore } from "../stores/appCommands";
import BrandLogo from "./BrandLogo.vue";
import { createWindowControls } from "../ui/windowControls";

type MenuName = "file" | "view" | "help";

const router = useRouter();
const settingsStore = useSettingsStore();
const appCommandsStore = useAppCommandsStore();

const openMenu = ref<MenuName | null>(null);
const isMaximized = ref(false);

const tauriWindow = "__TAURI_INTERNALS__" in window ? getCurrentWindow() : null;
const windowControls = createWindowControls(
  tauriWindow ?? {
    minimize: async () => undefined,
    toggleMaximize: async () => undefined,
    isMaximized: async () => false,
    close: async () => undefined,
  },
);

let unlistenResize: (() => void) | null = null;

function toggleMenu(menu: MenuName) {
  openMenu.value = openMenu.value === menu ? null : menu;
}

function closeMenu() {
  openMenu.value = null;
}

async function handleImportBooks() {
  closeMenu();
  appCommandsStore.issue("import-books");
  if (router.currentRoute.value.name !== "library") {
    await router.push({ name: "library" });
  }
}

async function handleNavigate(name: string, query?: Record<string, string>) {
  closeMenu();
  await router.push({ name, query });
}

function handleToggleTheme() {
  settingsStore.toggleTheme();
  closeMenu();
}

async function refreshMaximizedState() {
  try {
    isMaximized.value = await windowControls.isMaximized();
  } catch {
    isMaximized.value = false;
  }
}

async function handleMinimize() {
  try {
    await windowControls.minimize();
  } catch {
    /* 浏览器预览降级处理 */
  }
}

async function handleToggleMaximize() {
  try {
    isMaximized.value = await windowControls.toggleMaximize();
  } catch {
    /* 浏览器预览降级处理 */
  }
}

async function handleCloseWindow() {
  try {
    await windowControls.close();
  } catch {
    /* 浏览器预览降级处理 */
  }
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!(event.target as Element).closest(".app-menu")) {
    closeMenu();
  }
}

function onDocumentKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    closeMenu();
  }
}

function onDragDoubleClick(event: MouseEvent) {
  if ((event.target as Element).closest("button")) return;
  void handleToggleMaximize();
}

onMounted(async () => {
  document.addEventListener("pointerdown", onDocumentPointerDown);
  document.addEventListener("keydown", onDocumentKeyDown);
  await refreshMaximizedState();

  try {
    if (tauriWindow) {
      unlistenResize = await tauriWindow.onResized(refreshMaximizedState);
    }
  } catch {
    /* 浏览器预览降级处理 */
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  document.removeEventListener("keydown", onDocumentKeyDown);
  unlistenResize?.();
});
</script>

<template>
  <header class="titlebar" data-tauri-drag-region @dblclick="onDragDoubleClick">
    <!-- 品牌 Logo 区 -->
    <div class="titlebar-brand" data-tauri-drag-region>
      <BrandLogo :size="24" label />
    </div>

    <!-- 应用下拉菜单 -->
    <nav class="menus" aria-label="应用菜单">
      <!-- 文件菜单 -->
      <div class="app-menu">
        <button
          type="button"
          :aria-expanded="openMenu === 'file'"
          @click.stop="toggleMenu('file')"
        >
          文件
        </button>
        <div v-if="openMenu === 'file'" class="menu-popover" role="menu">
          <button type="button" role="menuitem" @click="handleImportBooks">
            导入书籍
            <span>Ctrl+O</span>
          </button>
        </div>
      </div>

      <!-- 视图菜单 -->
      <div class="app-menu">
        <button
          type="button"
          :aria-expanded="openMenu === 'view'"
          @click.stop="toggleMenu('view')"
        >
          视图
        </button>
        <div v-if="openMenu === 'view'" class="menu-popover" role="menu">
          <button type="button" role="menuitem" @click="handleNavigate('library')">
            书架
          </button>
          <button type="button" role="menuitem" @click="handleNavigate('projects')">
            翻译工程
          </button>
          <button type="button" role="menuitem" @click="handleNavigate('history')">
            历史
          </button>
          <button type="button" role="menuitem" @click="handleNavigate('settings')">
            设置
          </button>
          <div class="menu-separator" />
          <button type="button" role="menuitem" @click="handleToggleTheme">
            <component :is="settingsStore.theme === 'dark' ? Sun : Moon" :size="15" />
            切换到{{ settingsStore.theme === "dark" ? "浅色" : "深色" }}主题
          </button>
        </div>
      </div>

      <!-- 帮助菜单 -->
      <div class="app-menu">
        <button
          type="button"
          :aria-expanded="openMenu === 'help'"
          @click.stop="toggleMenu('help')"
        >
          帮助
        </button>
        <div v-if="openMenu === 'help'" class="menu-popover" role="menu">
          <button
            type="button"
            role="menuitem"
            @click="handleNavigate('settings', { section: 'resources' })"
          >
            语言资源
          </button>
          <button
            type="button"
            role="menuitem"
            @click="handleNavigate('settings', { section: 'about' })"
          >
            关于与数据来源
          </button>
        </div>
      </div>
    </nav>

    <!-- 窗口拖拽充填区 -->
    <div class="drag-fill" data-tauri-drag-region />

    <!-- 窗口控制按钮组 -->
    <div class="window-controls">
      <button
        type="button"
        aria-label="最小化窗口"
        title="最小化"
        @click="handleMinimize"
      >
        <Minus :size="16" />
      </button>

      <button
        type="button"
        :aria-label="isMaximized ? '还原窗口' : '最大化窗口'"
        :title="isMaximized ? '还原' : '最大化'"
        @click="handleToggleMaximize"
      >
        <Square v-if="!isMaximized" :size="13" />
        <Maximize2 v-else :size="14" />
      </button>

      <button
        type="button"
        class="window-close"
        aria-label="关闭窗口"
        title="关闭"
        @click="handleCloseWindow"
      >
        <X :size="17" />
      </button>
    </div>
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
  user-select: none;
}

.titlebar-brand {
  display: flex;
  align-items: center;
  padding: 0 16px;
  font-weight: 700;
  font-size: 15px;
}

.menus {
  display: flex;
  align-items: stretch;
  padding-left: 8px;
}

.app-menu {
  position: relative;
  display: flex;
  align-items: center;
  margin-right: 4px;
}

.app-menu > button {
  display: flex;
  align-items: center;
  border: 0;
  border-radius: 6px;
  padding: 6px 12px;
  color: var(--text);
  background: transparent;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: background 0.15s ease;
}

.app-menu > button:hover,
.app-menu > button[aria-expanded="true"] {
  background: var(--surface-muted);
}

.menu-popover {
  position: absolute;
  z-index: var(--z-menu);
  top: calc(100% - 4px);
  left: 0;
  min-width: 220px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 6px;
  background: var(--surface-raised);
  box-shadow: var(--shadow-md);
}

.menu-popover button {
  width: 100%;
  min-height: 32px;
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: 6px;
  padding: 6px 12px;
  color: var(--text);
  background: transparent;
  text-align: left;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.menu-popover button:hover,
.menu-popover button:focus-visible {
  background: var(--accent-soft);
  color: var(--accent);
  outline: none;
}

.menu-popover button span {
  margin-left: auto;
  color: var(--text-faint);
  font: 12px var(--font-label);
}

.menu-separator {
  height: 1px;
  margin: 6px 8px;
  background: var(--border);
}

.drag-fill {
  flex: 1;
}

.window-controls {
  display: flex;
  margin-left: auto;
}

.window-controls button {
  width: 48px;
  display: grid;
  place-items: center;
  border: 0;
  color: var(--text-muted);
  background: transparent;
  cursor: default;
  transition: all 0.15s ease;
}

.window-controls button:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.window-controls .window-close:hover {
  color: #fff;
  background: #e81123;
}

@media (max-width: 620px) {
  .titlebar-brand {
    padding-left: 12px;
  }
  .titlebar-brand :deep(strong) {
    display: none;
  }
}
</style>

