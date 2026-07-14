<script setup lang="ts">
// 应用外壳：Naive UI 全局配置 + 左侧入口栏 + 右侧内容区（路由出口）。
import { computed, h, type Component } from "vue";
import { useRoute, useRouter, RouterView } from "vue-router";
import {
  NConfigProvider,
  NLayout,
  NLayoutSider,
  NLayoutContent,
  NMenu,
  NGlobalStyle,
  NMessageProvider,
  NDialogProvider,
  NButton,
  NTooltip,
  darkTheme,
  type MenuOption,
} from "naive-ui";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "./stores/settings";

const router = useRouter();
const route = useRoute();

const settings = useSettingsStore();
const { theme } = storeToRefs(settings);
const naiveTheme = computed(() => (theme.value === "dark" ? darkTheme : null));

// 内联 SVG 图标：避免为几枚图标引入 xicons 依赖。stroke=currentColor 跟随主题。
function icon(paths: string): Component {
  return () =>
    h(
      "svg",
      {
        viewBox: "0 0 24 24",
        width: "18",
        height: "18",
        fill: "none",
        stroke: "currentColor",
        "stroke-width": "1.8",
        "stroke-linecap": "round",
        "stroke-linejoin": "round",
      },
      paths.split("|").map((d) => h("path", { d }))
    );
}

const IconLibrary = icon("M4 5v14|M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2|M9 3v14");
const IconHistory = icon("M3 12a9 9 0 1 0 3-6.7L3 8|M3 4v4h4|M12 8v4l3 2");
const IconProjects = icon(
  "M4 4h7l2 2h7v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z|M9 13h6|M12 10v6"
);
const IconSettings = icon(
  "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z|M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-2.7 1.1V21a2 2 0 1 1-4 0v-.1A1.6 1.6 0 0 0 7 19.4a1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0-1.1-2.7H1a2 2 0 1 1 0-4h.1A1.6 1.6 0 0 0 2.6 7a1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H7a1.6 1.6 0 0 0 1-1.5V1a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V7a1.6 1.6 0 0 0 1.5 1H23a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1Z"
);

// 阅读视图从书架点开某本书进入（需 libraryId），不在导航里做无参入口。
// 分组结构参考侧栏：标签 + 归组的入口。
const menuOptions: MenuOption[] = [
  {
    type: "group",
    label: "阅读",
    key: "grp-read",
    children: [
      { label: "书架", key: "library", icon: () => h(IconLibrary) },
      { label: "历史", key: "history", icon: () => h(IconHistory) },
    ],
  },
  {
    type: "group",
    label: "创作",
    key: "grp-create",
    children: [{ label: "翻译工程", key: "projects", icon: () => h(IconProjects) }],
  },
  {
    type: "group",
    label: "其他",
    key: "grp-misc",
    children: [{ label: "设置", key: "settings", icon: () => h(IconSettings) }],
  },
];

// 每个页面在内容区顶部的标题 + 图标；reader 走沉浸式，无页头。
const pageMeta: Record<string, { title: string; icon: Component }> = {
  library: { title: "书架", icon: IconLibrary },
  history: { title: "历史记录", icon: IconHistory },
  settings: { title: "设置", icon: IconSettings },
};

const currentPage = computed(() => pageMeta[route.name as string]);
// reader（阅读）与 translate（编辑器）都走沉浸式：隐藏侧栏、无页头、去内容留白。
const isImmersive = computed(() => route.name === "reader" || route.name === "translate");

// 子流程页高亮其入口来源：阅读页从书架进入 → 高亮书架；编辑器从翻译工程进入 → 高亮翻译工程。
const activeKey = computed(() => {
  const name = route.name as string;
  if (name === "reader") return "library";
  if (name === "translate") return "projects";
  return name;
});

function handleMenuSelect(key: string) {
  router.push({ name: key });
}
</script>

<template>
  <NConfigProvider :theme="naiveTheme">
    <NGlobalStyle />
    <NLayout has-sider style="height: 100vh">
      <NLayoutSider
        v-if="!isImmersive"
        bordered
        :width="200"
        :native-scrollbar="false"
        content-style="display: flex; flex-direction: column; height: 100%"
      >
        <div class="brand">
          <span class="brand__mark">鈴</span>
          <span class="brand__name">SuzuRead</span>
        </div>

        <NMenu
          class="nav"
          :value="activeKey"
          :options="menuOptions"
          :indent="20"
          @update:value="handleMenuSelect"
        />

        <div class="sider-foot">
          <NTooltip trigger="hover" placement="right">
            <template #trigger>
              <NButton quaternary circle @click="settings.toggleTheme()">
                <template #icon>
                  <span class="theme-glyph">{{ theme === "dark" ? "☾" : "☀" }}</span>
                </template>
              </NButton>
            </template>
            切换到{{ theme === "dark" ? "浅色" : "深色" }}主题
          </NTooltip>
        </div>
      </NLayoutSider>

      <NLayoutContent
        class="content"
        :class="{ 'content--reader': isImmersive }"
        :native-scrollbar="false"
        content-style="min-height: 100%"
      >
        <NMessageProvider>
          <NDialogProvider>
            <div class="page" :class="{ 'page--reader': isImmersive }">
              <header v-if="currentPage" class="page-head">
                <span class="page-head__icon"><component :is="currentPage.icon" /></span>
                <h1 class="page-head__title">{{ currentPage.title }}</h1>
              </header>
              <div class="page-body">
                <RouterView />
              </div>
            </div>
          </NDialogProvider>
        </NMessageProvider>
      </NLayoutContent>
    </NLayout>
  </NConfigProvider>
</template>

<style scoped>
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 20px 20px 16px;
}
.brand__mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 8px;
  background: #d98c5f;
  color: #fff;
  font-size: 17px;
  font-weight: 700;
}
.brand__name {
  font-size: 18px;
  font-weight: 600;
  letter-spacing: 0.5px;
}
.nav {
  flex: 1;
}
.sider-foot {
  padding: 12px 16px;
  display: flex;
  justify-content: center;
}
.theme-glyph {
  font-size: 16px;
  line-height: 1;
}
.content {
  height: 100vh;
}
/* 内容区统一留白：各视图自身不必再包一层大 padding。 */
.content:not(.content--reader) :deep(> .n-layout-scroll-container) {
  padding: 28px 36px 36px;
}
.content--reader :deep(> .n-layout-scroll-container) {
  padding: 0;
  overflow: hidden;
}
.page {
  max-width: 1080px;
  margin: 0 auto;
}
.page--reader {
  max-width: none;
  height: 100vh;
}
.page--reader .page-body {
  height: 100vh;
}
/* 页头：大标题 + 图标，与下方内容拉开间距，不让内容贴顶。 */
.page-head {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 28px;
}
.page-head__icon {
  display: inline-flex;
  color: #d98c5f;
}
.page-head__icon :deep(svg) {
  width: 28px;
  height: 28px;
}
.page-head__title {
  margin: 0;
  font-size: 26px;
  font-weight: 700;
  letter-spacing: 0.5px;
}
</style>
