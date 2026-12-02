<script setup lang="ts">
import { computed, onMounted } from "vue";
import {
  NAlert,
  NButton,
  NInput,
  NInputNumber,
  NSelect,
  NSkeleton,
  NSwitch,
  NTag,
  useDialog,
  useMessage,
} from "naive-ui";
import type { AiRole, AiService } from "../../../api/ai";
import { CONTEXT_PRESETS, MAX_CONTEXT_CHARS } from "../aiSettings";
import { useAiSettingsController } from "../composables/useAiSettingsController";
import SettingsSection from "./SettingsSection.vue";

defineProps<{ open: boolean }>();
defineEmits<{ (event: "update:open", value: boolean): void }>();

const dialog = useDialog();
const message = useMessage();
const ai = useAiSettingsController();

const ROLES: { key: AiRole; label: string; hint: string }[] = [
  { key: "chat", label: "对话", hint: "阅读与翻译页的问答，建议用理解力最强的模型" },
  { key: "translate", label: "翻译", hint: "译文基稿，用量最大，可选性价比高的" },
  { key: "organize", label: "整理", hint: "结构判断等整理工作，小模型就够" },
];
const serviceOptions = computed(() =>
  ai.services.value.map((service) => ({ label: service.name, value: service.id })),
);
const status = computed(() => {
  const count = ai.services.value.length;
  return count
    ? { type: "success" as const, label: `${count} 个服务` }
    : { type: "default" as const, label: "未配置" };
});

function setNoAuth(value: boolean) {
  const apply = () => ai.applyNoAuth(value);
  if (value && ai.hasApiKey.value) {
    dialog.warning({
      title: "切换为无需鉴权",
      content: "保存配置后，这个服务的 API Key 将从系统凭据管理器中删除。是否继续？",
      positiveText: "继续",
      negativeText: "取消",
      onPositiveClick: apply,
    });
    return;
  }
  apply();
}

function confirmRemove(service: AiService) {
  dialog.warning({
    title: `删除服务「${service.name}」`,
    content: "它的 API Key 会一并删除；使用它的用途改用列表里的第一个服务。",
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: () => void ai.remove(service.id),
  });
}

async function save() {
  if (await ai.save()) message.success("AI 服务已保存");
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
    description="OpenAI-compatible 服务，可按用途分配"
    :open="open"
    @update:open="$emit('update:open', $event)"
  >
    <template #action>
      <NTag size="small" :type="status.type" :bordered="false">{{ status.label }}</NTag>
    </template>

    <div v-if="ai.loading.value" class="ai-loading">
      <NSkeleton text :repeat="3" />
    </div>

    <div v-else class="ai-settings-body">
      <NAlert type="info" :show-icon="false" class="ai-security-note">
        API Key 仅保存在操作系统凭据管理器中，SQLite 和前端都不会保存或读取明文。
      </NAlert>

      <ul v-if="ai.services.value.length" class="service-list">
        <li v-for="service in ai.services.value" :key="service.id">
          <button
            type="button"
            class="service-row"
            :aria-expanded="ai.draft.value?.id === service.id"
            @click="ai.edit(service)"
          >
            <strong>{{ service.name }}</strong>
            <span>{{ service.model }}</span>
            <small v-if="!service.noAuth && !service.hasApiKey">缺少 Key</small>
          </button>
        </li>
      </ul>
      <NButton
        v-if="ai.services.value.length && !(ai.draft.value && ai.draft.value.id === null)"
        text
        type="primary"
        class="service-add"
        @click="ai.addNew"
      >
        添加服务
      </NButton>

      <div v-if="ai.draft.value" class="service-form">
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
              默认追加 <code>/chat/completions</code>；也接受完整
              endpoint。请保留服务所需的版本路径。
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

          <label class="setting-field">
            <span class="field-label">名称</span>
            <NInput v-model:value="ai.draft.value.name" placeholder="留空则用模型名" />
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

          <div class="setting-field setting-field--wide">
            <span class="field-label">上下文长度（字）</span>
            <div class="context-row">
              <NInputNumber
                v-model:value="ai.draft.value.contextChars"
                :step="1000"
                :min="0"
                :max="MAX_CONTEXT_CHARS"
                :show-button="false"
              />
              <NButton
                v-for="preset in CONTEXT_PRESETS"
                :key="preset.chars"
                secondary
                size="small"
                :type="ai.draft.value.contextChars === preset.chars ? 'primary' : 'default'"
                @click="ai.draft.value.contextChars = preset.chars"
              >
                {{ preset.label }}
              </NButton>
            </div>
            <small>
              每次请求最多发送的字数，8,000 到 400,000。中文和日文大约 1 字 ≈ 1
              token，建议不超过模型上下文的一半；英文按字数算会偏保守。
            </small>
          </div>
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
            v-if="ai.editingService.value"
            text
            type="error"
            class="service-delete"
            @click="confirmRemove(ai.editingService.value)"
          >
            删除
          </NButton>
          <NButton v-if="ai.services.value.length" quaternary @click="ai.cancel">收起</NButton>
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
            保存
          </NButton>
        </div>
        <p class="ai-test-note">
          测试使用当前表单草稿并发送一次最小对话请求，可能产生极少量 token；测试不会自动保存配置。
        </p>
      </div>
      <NAlert v-else-if="ai.error.value" type="error" :show-icon="false" class="ai-result">
        {{ ai.error.value }}
      </NAlert>

      <div v-if="ai.services.value.length > 1" class="role-list">
        <span class="field-label">用途</span>
        <label v-for="role in ROLES" :key="role.key" class="role-row">
          <div>
            <span class="field-label">{{ role.label }}</span>
            <small>{{ role.hint }}</small>
          </div>
          <NSelect
            :value="ai.roles.value[role.key]"
            :options="serviceOptions"
            @update:value="(id: string) => ai.setRole(role.key, id)"
          />
        </label>
      </div>
    </div>
  </SettingsSection>
</template>

<style scoped>
.ai-loading,
.ai-settings-body {
  border-top: 1px solid var(--border);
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
.role-row small,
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

.service-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.service-row {
  width: 100%;
  display: flex;
  align-items: baseline;
  gap: 12px;
  border: 0;
  border-bottom: 1px solid var(--border);
  padding: 10px 8px;
  color: var(--text);
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.service-row:hover,
.service-row[aria-expanded="true"] {
  background: var(--surface-muted);
}
.service-row span {
  min-width: 0;
  overflow: hidden;
  color: var(--text-muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.service-row small {
  margin-left: auto;
  color: var(--danger);
  font-size: 11px;
}
.service-add {
  margin-top: 10px;
}
.service-form {
  margin-top: 18px;
}
.service-delete {
  margin-right: auto;
}
.context-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.context-row :deep(.n-input-number) {
  width: 160px;
}
.role-list {
  margin-top: 24px;
  border-top: 1px solid var(--border);
  padding-top: 16px;
}
.role-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(180px, 240px);
  align-items: center;
  gap: 16px;
  padding: 10px 2px;
}
.role-row > div {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

@media (max-width: 680px) {
  .role-row {
    grid-template-columns: 1fr;
  }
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
