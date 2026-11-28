<script setup lang="ts">
import { nextTick, reactive, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import AiSettingsSection from "./components/AiSettingsSection.vue";
import AppearanceSettingsSection from "./components/AppearanceSettingsSection.vue";
import DictionarySettingsSection from "./components/DictionarySettingsSection.vue";

const route = useRoute();
const router = useRouter();

type SettingsSectionId = "appearance" | "ai" | "resources";

// 展开状态属于设置页面的临时视图状态，不写入持久化设置，进入页面时全部折叠。
const expanded = reactive<Record<SettingsSectionId, boolean>>({
  appearance: false,
  ai: false,
  resources: false,
});

function isSettingsSection(value: string): value is SettingsSectionId {
  return value === "appearance" || value === "ai" || value === "resources";
}

async function focusRequestedSection() {
  const section = typeof route.query.section === "string" ? route.query.section : "";
  if (!section) return;

  // 旧链接仍可访问，但关于内容已不再混在设置页中，使用 replace 避免留下过期历史记录。
  if (section === "about") {
    await router.replace({ name: "about" });
    return;
  }
  if (!isSettingsSection(section)) return;

  expanded[section] = true;
  await nextTick();
  document.getElementById(section)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

// query 可由阅读页在当前设置路由内更新，因此不能只在 mounted 时读取一次。
watch(
  () => route.query.section,
  () => void focusRequestedSection(),
  { immediate: true },
);
</script>

<template>
  <div class="settings-route route-view">
    <header>
      <h1 class="view-title">设置</h1>
      <p class="view-description">管理界面外观、AI 服务与离线语言资源。</p>
    </header>
    <div class="settings-view">
      <AppearanceSettingsSection v-model:open="expanded.appearance" />
      <AiSettingsSection v-model:open="expanded.ai" />
      <DictionarySettingsSection v-model:open="expanded.resources" />
    </div>
  </div>
</template>

<style scoped>
/* A single reading-width column, centred like the other pages rather than hugging the left. */
.settings-route {
  width: min(936px, 100%);
}

.settings-route > header {
  margin-bottom: 28px;
}

.settings-view {
  display: grid;
  gap: 0;
  max-width: 860px;
}
</style>
