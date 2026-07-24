<script setup lang="ts">
/**
 * 左侧全局导航栏组件 (App Nav Rail)
 * 专注呈现导航 Rails 界面布局与交互呈现
 */
import { useAppNavigation } from "../composables/useAppNavigation";

const {
  primaryNavItems,
  settingsNavItem,
  activeNavKey,
  navigateTo,
} = useAppNavigation();
</script>

<template>``
  <!-- 布局容器 (Layout Container)  -->
  <nav class="app-nav" aria-label="主导航">

    <!-- 主导航项区域 (Primary Navigation Items)  -->
    <div class="nav-items">

      <!-- 主导航项循环渲染 -->
      <button
        v-for="item in primaryNavItems"
        :key="item.key"
        type="button"
        :title="item.label"
        :aria-label="item.label"
        :aria-current="activeNavKey === item.key ? 'page' : undefined"
        :class="{ active: activeNavKey === item.key }"
        @click="navigateTo(item.key)"
      >
        <component :is="item.icon" :size="24" :stroke-width="1.8" />
        <span>{{ item.label }}</span>
      </button>

    </div>

    <!-- 底部设置项按钮 (Bottom Settings Button)  -->
    <button
      class="nav-settings"
      type="button"
      :title="settingsNavItem.label"
      :aria-label="settingsNavItem.label"
      :aria-current="activeNavKey === settingsNavItem.key ? 'page' : undefined"
      :class="{ active: activeNavKey === settingsNavItem.key }"
      @click="navigateTo(settingsNavItem.key)"
    >
      <component :is="settingsNavItem.icon" :size="24" :stroke-width="1.8" />
      <span>{{ settingsNavItem.label }}</span>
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

