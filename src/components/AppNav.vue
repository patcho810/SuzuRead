<script setup lang="ts">
/**
 * 左侧全局导航栏组件 (App Nav Rail)
 * 专注呈现导航 Rails 界面布局与交互呈现
 */
import { useAppNavigation } from "../composables/useAppNavigation";

const { primaryNavItems, settingsNavItem, aboutNavItem, activeNavKey, navigateTo } =
  useAppNavigation();
const utilityNavItems = [settingsNavItem, aboutNavItem];

function navigateNav(key: string) {
  void navigateTo(key);
}
</script>

<template>
  <nav class="app-nav" aria-label="主导航">
    <div class="nav-items">
      <button
        v-for="item in primaryNavItems"
        :key="item.key"
        type="button"
        class="nav-btn"
        :title="item.label"
        :aria-label="item.label"
        :aria-current="activeNavKey === item.key ? 'page' : undefined"
        :class="{ active: activeNavKey === item.key }"
        @click="navigateNav(item.key)"
      >
        <div class="nav-indicator" />
        <div class="nav-icon-wrap">
          <component :is="item.icon" :size="20" :stroke-width="2" />
        </div>
        <span class="nav-label">{{ item.label }}</span>
      </button>
    </div>

    <!-- 应用级入口与内容导航分组 -->
    <div class="nav-bottom">
      <button
        v-for="item in utilityNavItems"
        :key="item.key"
        class="nav-btn nav-btn--utility"
        type="button"
        :title="item.label"
        :aria-label="item.label"
        :aria-current="activeNavKey === item.key ? 'page' : undefined"
        :class="{ active: activeNavKey === item.key }"
        @click="navigateNav(item.key)"
      >
        <div class="nav-indicator" />
        <div class="nav-icon-wrap">
          <component :is="item.icon" :size="20" :stroke-width="2" />
        </div>
        <span class="nav-label">{{ item.label }}</span>
      </button>
    </div>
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
  padding: 10px 0;
  user-select: none;
  z-index: 10;
}

.nav-items {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 100%;
  align-items: center;
}

.nav-btn {
  position: relative;
  width: 52px;
  height: 52px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  border: 0;
  border-radius: var(--radius-md);
  color: var(--text-muted);
  background: transparent;
  cursor: pointer;
  transition: all var(--transition-base);
}

.nav-btn--utility {
  flex: 0 0 auto;
}

.nav-bottom {
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 100%;
  align-items: center;
  margin-top: auto;
}

.nav-icon-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  transition: transform var(--transition-base);
}

.nav-label {
  font-size: 10.5px;
  font-weight: 500;
  line-height: 1;
  letter-spacing: -0.2px;
  transition: color var(--transition-base);
}

.nav-indicator {
  position: absolute;
  left: 0;
  top: 50%;
  transform: translateY(-50%) scaleY(0);
  width: 3px;
  height: 18px;
  border-radius: 0 3px 3px 0;
  background: var(--accent);
  transition:
    transform var(--transition-base),
    opacity var(--transition-base);
  opacity: 0;
}

.nav-btn:hover {
  color: var(--text);
  background: var(--surface-muted);
}

.nav-btn:hover .nav-icon-wrap {
  transform: scale(1.06);
}

.nav-btn.active {
  color: var(--accent);
  background: var(--accent-soft);
  font-weight: 600;
}

.nav-btn.active .nav-label {
  color: var(--accent);
  font-weight: 600;
}

.nav-btn.active .nav-indicator {
  transform: translateY(-50%) scaleY(1);
  opacity: 1;
}

.nav-btn:active {
  transform: scale(0.96);
}
</style>
