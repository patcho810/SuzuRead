<script setup lang="ts">
/**
 * 全局外壳根组件 (App Shell)
 * 包含全局配置提供者 (NConfigProvider)、无边框标题栏/导航布局与视图路由
 */
import { computed } from "vue";
import { RouterView, useRoute } from "vue-router";
import { NConfigProvider, NDialogProvider, NGlobalStyle, NMessageProvider } from "naive-ui";
import AppTitlebar from "./components/AppTitlebar.vue";
import AppNav from "./components/AppNav.vue";
import { useAppTheme } from "./theme/useAppTheme";

const route = useRoute();
const { naiveTheme, themeOverrides } = useAppTheme();

const isWorkspace = computed(() => route.name === "reader" || route.name === "translate");
</script>

<template>
  <!-- 全局组件 -->
  <NConfigProvider :theme="naiveTheme" :theme-overrides="themeOverrides">
    <!-- 全局样式 -->
    <NGlobalStyle />
    <!-- 全局消息 -->
    <NMessageProvider>
      <!-- 全局对话框 -->
      <NDialogProvider>
        <div class="app-frame">
          <!-- 标题栏 -->
          <AppTitlebar />
          <!-- 内容区域 -->
          <div class="app-body">
            <!-- 侧边导航 -->
            <AppNav />
            <!-- 内容区域 -->
            <main class="app-content" :class="{ 'app-content--workspace': isWorkspace }">
              <RouterView :key="route.fullPath" />
            </main>
          </div>
        </div>
      </NDialogProvider>
    </NMessageProvider>
  </NConfigProvider>
</template>

<style scoped>
/* 全局样式 */
.app-frame {
  width: 100%;
  height: 100dvh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg);
}
/* 主体 */
.app-body {
  flex: 1;
  min-height: 0;
  display: flex;
}
/* 内容区域 */
.app-content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  background: var(--bg);
}
/* 全屏模式 */
.app-content--workspace {
  overflow: hidden;
}
/* 全局消息 */
:global(.n-message-container.n-message-container--top) {
  top: calc(var(--titlebar-height) + 12px);
}
</style>
