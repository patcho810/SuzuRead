<script setup lang="ts">
import { onMounted } from "vue";
import { NAlert, NButton, NInput, NSkeleton, NSwitch, NTag, useDialog, useMessage } from "naive-ui";
import { useAiSettingsController } from "../composables/useAiSettingsController";
import SettingsSection from "./SettingsSection.vue";

defineProps<{ open: boolean }>();
defineEmits<{ (event: "update:open", value: boolean): void }>();

const dialog = useDialog();
const message = useMessage();
const ai = useAiSettingsController();

function setNoAuth(value: boolean) {
  const apply = () => ai.applyNoAuth(value);
  if (value && ai.hasApiKey.value) {
    dialog.warning({
      title: "切换为无需鉴权",
      content: "保存配置后，现有 API Key 将从系统凭据管理器中删除。是否继续？",
      positiveText: "继续",
      negativeText: "取消",
      onPositiveClick: apply,
    });
    return;
  }
  apply();
}

async function save() {
  if (await ai.save()) message.success("AI 配置已保存");
}

async function test() {
  if (await ai.test()) message.success("AI 服务连接成功");
}

onMounted(() => void ai.load());
</script>

<template>
  <SettingsSection
    id="ai"
    title="AI 服务"
    description="单一 OpenAI-compatible 配置"
    :open="open"
    @update:open="$emit('update:open', $event)"
  >
    <template #action>
      <NTag size="small" :type="ai.status.value.type" :bordered="false">
        {{ ai.status.value.label }}
      </NTag>
    </template>

    <div v-if="ai.loading.value" class="ai-loading">
      <NSkeleton text :repeat="3" />
    </div>

    <div v-else class="ai-settings-body">
      <NAlert type="info" :show-icon="false" class="ai-security-note">
        API Key 仅保存在操作系统凭据管理器中，SQLite 和前端都不会保存或读取明文。
      </NAlert>

      <div class="ai-form-grid">
        <label class="setting-field setting-field--wide">
          <span class="field-label">Base URL</span>
          <NInput
            v-model:value="ai.draft.value.baseUrl"
            placeholder="例如 https://api.example.com/v1"
            clearable
            @update:value="ai.markUnverified"
          />
          <small>
            默认追加 <code>/chat/completions</code>；也接受完整 endpoint。请保留服务所需的版本路径。
          </small>
        </label>

        <label class="setting-field">
          <span class="field-label">模型</span>
          <NInput
            v-model:value="ai.draft.value.model"
            placeholder="由服务商提供的模型 ID"
            clearable
            @update:value="ai.markUnverified"
          />
        </label>

        <div class="auth-mode-row">
          <div>
            <span class="field-label">无需鉴权</span>
            <small>用于 Ollama 等不要求 Bearer Token 的本地服务。</small>
          </div>
          <NSwitch :value="ai.draft.value.noAuth" @update:value="setNoAuth" />
        </div>

        <label v-if="!ai.draft.value.noAuth" class="setting-field setting-field--wide">
          <span class="field-label">API Key</span>
          <NInput
            v-model:value="ai.draft.value.apiKey"
            type="password"
            show-password-on="click"
            :placeholder="ai.keyPlaceholder.value"
            @update:value="ai.markUnverified"
          />
          <small>
            {{ ai.hasApiKey.value ? "已有 Key；留空会沿用，输入新值会覆盖。" : "尚未保存 Key。" }}
          </small>
        </label>
      </div>

      <NAlert v-if="ai.error.value" type="error" :show-icon="false" class="ai-result">
        {{ ai.error.value }}
      </NAlert>
      <NAlert
        v-else-if="ai.testResult.value"
        :type="ai.testResult.value.ok ? 'success' : 'error'"
        :show-icon="false"
        class="ai-result"
      >
        {{ ai.testResult.value.message }} · {{ ai.testResult.value.latencyMs }} ms
        <template v-if="ai.testResult.value.model"> · {{ ai.testResult.value.model }}</template>
      </NAlert>

      <div class="ai-actions">
        <NButton
          secondary
          :loading="ai.testing.value"
          :disabled="!ai.ready.value || ai.saving.value"
          @click="test"
        >
          测试连接
        </NButton>
        <NButton
          type="primary"
          :loading="ai.saving.value"
          :disabled="!ai.ready.value || ai.testing.value"
          @click="save"
        >
          保存配置
        </NButton>
      </div>
      <p class="ai-test-note">
        测试使用当前表单草稿并发送一次最小对话请求，可能产生极少量 token；测试不会自动保存配置。
      </p>
    </div>
  </SettingsSection>
</template>

<style scoped>
.ai-loading,
.ai-settings-body {
  border-top: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent);
  padding: 20px 2px 24px;
}

.ai-loading {
  padding-block: 28px;
}
.ai-security-note {
  margin-bottom: 20px;
}

.ai-form-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(220px, 0.65fr);
  gap: 18px 20px;
}

.setting-field {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.setting-field--wide,
.auth-mode-row {
  grid-column: 1 / -1;
}

.field-label {
  color: var(--text);
  font-size: 13px;
  font-weight: 650;
}

.setting-field small,
.auth-mode-row small,
.ai-test-note {
  color: var(--text-faint);
  font-size: 11px;
  line-height: 1.55;
}

.setting-field small code {
  font-family: var(--font-label);
}

.auth-mode-row {
  min-height: 62px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  border-block: 1px solid color-mix(in srgb, var(--border) 72%, transparent);
  padding: 12px 2px;
}

.auth-mode-row > div {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.ai-result {
  margin-top: 18px;
}

.ai-actions {
  display: flex;
  justify-content: flex-end;
  gap: 9px;
  margin-top: 20px;
}

.ai-test-note {
  margin: 9px 0 0;
  text-align: right;
}

@media (max-width: 680px) {
  .ai-form-grid {
    grid-template-columns: 1fr;
  }
  .ai-actions {
    justify-content: stretch;
  }
  .ai-actions :deep(.n-button) {
    flex: 1;
  }
  .ai-test-note {
    text-align: left;
  }
}
</style>
