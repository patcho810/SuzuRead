<script setup lang="ts">
/**
 * 左侧全局导航栏组件 (App Nav Rail)
 */
import { computed, type Component } from "vue";
import { useRoute, useRouter } from "vue-router";
import { BookOpen, Languages, Library, Settings } from "@lucide/vue";
import { resolveActiveNav } from "../ui/appShell";

interface NavItem {
  /** 路由名称及高亮 key */
  key: string;
  /** 辅助提示与展示文本 */
  label: string;
  /** Lucide 图标组件 */
  icon: Component;
}

const route = useRoute();
const router = useRouter();

const activeNavKey = computed(() => resolveActiveNav(route.name));

const primaryNavItems: NavItem[] = [
  { key: "library", label: "书架", icon: Library },
  { key: "reader", label: "阅读", icon: BookOpen },
  { key: "projects", label: "翻译工程", icon: Languages },
];
</script>

<template>
  <nav class="app-nav" aria-label="主导航">
    <div class="nav-items">
      <button
        v-for="item in primaryNavItems"
        :key="item.key"
        type="button"
        :title="item.label"
        :aria-label="item.label"
        :aria-current="activeNavKey === item.key ? 'page' : undefined"
        :class="{ active: activeNavKey === item.key }"
        @click="router.push({ name: item.key })"
      >
        <component :is="item.icon" :size="24" :stroke-width="1.8" />
        <span>{{ item.label }}</span>
      </button>
    </div>

    <button
      class="nav-settings"
      type="button"
      title="设置"
      aria-label="设置"
      :aria-current="activeNavKey === 'settings' ? 'page' : undefined"
      :class="{ active: activeNavKey === 'settings' }"
      @click="router.push({ name: 'settings' })"
    >
      <Settings :size="24" :stroke-width="1.8" />
      <span>设置</span>
    </button>
  </nav>
</template>

<style scoped>
.app-nav {
  width: var(--rail-width);
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  border-right: 1px solid var(--border);
  background: var(--surface);
  padding: 12px 0;
}

.nav-items {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
  align-items: center;
}

.nav-items button,
.nav-settings {
  position: relative;
  width: 64px;
  height: 64px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  border: 0;
  border-radius: 12px;
  color: var(--text-muted);
  background: transparent;
  cursor: pointer;
  transition: all 0.2s ease;
}

.nav-settings {
  margin-top: auto;
}

.nav-items button:hover,
.nav-settings:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.nav-items button.active,
.nav-settings.active {
  color: var(--accent);
  background: var(--accent-soft);
  font-weight: 600;
}

.nav-items span,
.nav-settings span {
  font-size: 11px;
  font-weight: 500;
  line-height: 1;
}
</style>

