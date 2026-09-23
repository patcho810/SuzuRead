<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { Moon, Sun } from "@lucide/vue";
import type { ThemeMode } from "../../stores/settings";
import type { PrimaryRouteName } from "../../ui/appShell";

type MenuName = "file" | "view" | "help";

defineProps<{ theme: ThemeMode }>();
const emit = defineEmits<{
  (event: "import-books"): void;
  (event: "navigate", name: PrimaryRouteName, query?: Record<string, string>): void;
  (event: "toggle-theme"): void;
}>();

const openMenu = ref<MenuName | null>(null);

function toggleMenu(menu: MenuName) {
  openMenu.value = openMenu.value === menu ? null : menu;
}

function closeMenu() {
  openMenu.value = null;
}

function run(action: () => void) {
  closeMenu();
  action();
}

function onDocumentPointerDown(event: PointerEvent) {
  if (!(event.target as Element).closest(".app-menu")) closeMenu();
}

function onDocumentKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") closeMenu();
}

onMounted(() => {
  document.addEventListener("pointerdown", onDocumentPointerDown);
  document.addEventListener("keydown", onDocumentKeyDown);
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  document.removeEventListener("keydown", onDocumentKeyDown);
});
</script>

<template>
  <nav class="menus" aria-label="应用菜单">
    <div class="app-menu">
      <button type="button" :aria-expanded="openMenu === 'file'" @click.stop="toggleMenu('file')">
        文件
      </button>
      <div v-if="openMenu === 'file'" class="menu-popover" role="menu">
        <button type="button" role="menuitem" @click="run(() => emit('import-books'))">
          导入书籍<span>Ctrl+O</span>
        </button>
      </div>
    </div>

    <div class="app-menu">
      <button type="button" :aria-expanded="openMenu === 'view'" @click.stop="toggleMenu('view')">
        视图
      </button>
      <div v-if="openMenu === 'view'" class="menu-popover" role="menu">
        <button type="button" role="menuitem" @click="run(() => emit('navigate', 'library'))">
          书架
        </button>
        <button type="button" role="menuitem" @click="run(() => emit('navigate', 'projects'))">
          翻译工程
        </button>
        <button type="button" role="menuitem" @click="run(() => emit('navigate', 'history'))">
          历史
        </button>
        <button type="button" role="menuitem" @click="run(() => emit('navigate', 'settings'))">
          设置
        </button>
        <div class="menu-separator" />
        <button type="button" role="menuitem" @click="run(() => emit('toggle-theme'))">
          <component :is="theme === 'dark' ? Sun : Moon" :size="15" />
          切换到{{ theme === "dark" ? "浅色" : "深色" }}主题
        </button>
      </div>
    </div>

    <div class="app-menu">
      <button type="button" :aria-expanded="openMenu === 'help'" @click.stop="toggleMenu('help')">
        帮助
      </button>
      <div v-if="openMenu === 'help'" class="menu-popover" role="menu">
        <button
          type="button"
          role="menuitem"
          @click="run(() => emit('navigate', 'settings', { section: 'resources' }))"
        >
          语言资源
        </button>
        <button type="button" role="menuitem" @click="run(() => emit('navigate', 'about'))">
          关于与数据来源
        </button>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.menus {
  display: flex;
  align-items: center;
  padding-left: 10px;
  gap: 4px;
}

.app-menu {
  position: relative;
  display: flex;
  align-items: center;
}

.app-menu > button {
  display: flex;
  align-items: center;
  border: 0;
  border-radius: var(--radius-sm);
  padding: 5px 11px;
  color: var(--text-muted);
  background: transparent;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all var(--transition-base);
}

.app-menu > button:hover,
.app-menu > button[aria-expanded="true"] {
  color: var(--text);
  background: var(--surface-muted);
}

.menu-popover {
  position: absolute;
  z-index: var(--z-menu);
  top: calc(100% + 4px);
  left: 0;
  min-width: 220px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 6px;
  background: var(--surface-raised);
  box-shadow: var(--shadow-lg);
  animation: menu-appear 0.15s cubic-bezier(0.16, 1, 0.3, 1);
}

@keyframes menu-appear {
  from {
    opacity: 0;
    transform: translateY(-4px) scale(0.98);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

.menu-popover button {
  width: 100%;
  min-height: 32px;
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: var(--radius-sm);
  padding: 6px 12px;
  color: var(--text);
  background: transparent;
  text-align: left;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all var(--transition-base);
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
  font: 11.5px var(--font-label);
}

.menu-separator {
  height: 1px;
  margin: 5px 6px;
  background: var(--border);
}
</style>
