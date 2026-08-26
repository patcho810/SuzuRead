<script setup lang="ts">
import { NButton, NButtonGroup } from "naive-ui";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "../../../stores/settings";
import SettingsSection from "./SettingsSection.vue";

defineProps<{ open: boolean }>();
defineEmits<{ (event: "update:open", value: boolean): void }>();

const settings = useSettingsStore();
const { theme } = storeToRefs(settings);
</script>

<template>
  <SettingsSection
    id="appearance"
    title="外观"
    description="界面主题"
    :open="open"
    @update:open="$emit('update:open', $event)"
  >
    <div class="appearance-options">
      <div>
        <strong>颜色主题</strong>
        <span>选择适合当前环境的界面亮度。</span>
      </div>
      <NButtonGroup size="small">
        <NButton :type="theme === 'light' ? 'primary' : 'default'" @click="theme = 'light'">
          浅色
        </NButton>
        <NButton :type="theme === 'dark' ? 'primary' : 'default'" @click="theme = 'dark'">
          深色
        </NButton>
      </NButtonGroup>
    </div>
  </SettingsSection>
</template>

<style scoped>
.appearance-options {
  min-height: 78px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  border-top: 1px solid color-mix(in srgb, var(--border) 68%, transparent);
  padding: 18px 2px 22px 30px;
}

.appearance-options > div {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.appearance-options strong {
  font-size: 13px;
  font-weight: 650;
}

.appearance-options span {
  color: var(--text-faint);
  font-size: 11px;
}

@media (max-width: 560px) {
  .appearance-options {
    align-items: flex-start;
    flex-direction: column;
    padding-left: 28px;
  }
}
</style>
