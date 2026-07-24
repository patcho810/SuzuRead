<script setup lang="ts">
/**
 * 全局外壳根组件 (App Shell)
 * 包含全局配置提供者 (NConfigProvider)、主题控制与无边框标题栏/导航布局
 */
import { computed, watchEffect } from "vue";
import { RouterView, useRoute } from "vue-router";
import {
  NConfigProvider,
  NDialogProvider,
  NGlobalStyle,
  NMessageProvider,
  darkTheme,
} from "naive-ui";
import { storeToRefs } from "pinia";
import AppTitlebar from "./components/AppTitlebar.vue";
import AppNav from "./components/AppNav.vue";
import { useSettingsStore } from "./stores/settings";
import { createNaiveOverrides } from "./theme/naive";

const route = useRoute();
const settingsStore = useSettingsStore();
const { theme } = storeToRefs(settingsStore);

const isDark = computed(() => theme.value === "dark");
const naiveTheme = computed(() => (isDark.value ? darkTheme : null));
const themeOverrides = computed(() => createNaiveOverrides(isDark.value));
const isWorkspace = computed(() => route.name === "reader" || route.name === "translate");

// 同步主题属性至 <html> 根节点
watchEffect(() => {
  document.documentElement.dataset.theme = theme.value;
});
</script>

<template>
  <NConfigProvider :theme="naiveTheme" :theme-overrides="themeOverrides">
    <NGlobalStyle />
    <NMessageProvider>
      <NDialogProvider>
        <div class="app-frame">
          <AppTitlebar />

          <div class="app-body">
            <AppNav />

            <main class="app-content" :class="{ 'app-content--workspace': isWorkspace }">
              <RouterView />
            </main>
          </div>
        </div>
      </NDialogProvider>
    </NMessageProvider>
  </NConfigProvider>
</template>

<style scoped>
.app-frame {
  width: 100%;
  height: 100dvh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg);
}

.app-body {
  flex: 1;
  min-height: 0;
  display: flex;
}

.app-content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  background: var(--bg);
}

.app-content--workspace {
  overflow: hidden;
}

:global(.n-message-container.n-message-container--top) {
  top: calc(var(--titlebar-height) + 12px);
}
</style>

