<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import {
  NAlert,
  NButton,
  NButtonGroup,
  NEmpty,
  NInput,
  NProgress,
  NSkeleton,
  NSwitch,
  NTag,
  NTooltip,
  useDialog,
  useMessage,
} from "naive-ui";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  Trash2,
  X,
} from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { storeToRefs } from "pinia";
import packageMeta from "../../../package.json";
import {
  getAiSettings,
  saveAiSettings,
  testAiConnection,
  type AiConnectionTestResult,
} from "../../api/ai";
import { useSettingsStore } from "../../stores/settings";
import {
  cancelDictionaryInstall,
  installDictionary,
  listDictionaryResources,
  onDictionaryInstallProgress,
  refreshDictionaryCatalog,
  removeDictionary,
  type DictionaryInstallProgress,
  type DictionaryResource,
} from "../../api/dictionary";
import {
  aiStatusMeta,
  isAiSettingsReady,
  toAiSettingsInput,
  type AiConnectionState,
  type AiSettingsDraft,
} from "./aiSettings";
import { formatBytes, phaseLabel, progressPercent, resourceAction } from "./dictionaryView";

const message = useMessage();
const dialog = useDialog();
const route = useRoute();
const settings = useSettingsStore();
const { theme } = storeToRefs(settings);

const resources = ref<DictionaryResource[]>([]);
const progress = ref<Record<string, DictionaryInstallProgress>>({});
const busy = ref(new Set<string>());
const loading = ref(true);
const refreshing = ref(false);
const catalogError = ref<string | null>(null);
let unlisten: (() => void) | null = null;

const hasResources = computed(() => resources.value.length > 0);
const appVersion = packageMeta.version;

const aiDraft = ref<AiSettingsDraft>({ baseUrl: "", model: "", noAuth: false, apiKey: "" });
const aiHasApiKey = ref(false);
const aiLoading = ref(true);
const aiSaving = ref(false);
const aiTesting = ref(false);
const aiError = ref<string | null>(null);
const aiTestResult = ref<AiConnectionTestResult | null>(null);
const aiConnectionState = ref<AiConnectionState>("unconfigured");
const aiReady = computed(() => isAiSettingsReady(aiDraft.value));
const aiStatus = computed(() => aiStatusMeta(aiConnectionState.value));
const aiKeyPlaceholder = computed(() => (
  aiHasApiKey.value ? "已安全保存；留空表示不修改" : "输入 API Key"
));

const sourceLinks = [
  { name: "JMdict", detail: "日语词形、读音与多语言释义，Electronic Dictionary Research and Development Group。", url: "https://www.edrdg.org/jmdict/j_jmdict.html" },
  { name: "IPAdic / MeCab", detail: "日语分词所用的形态素词典与分析器资源。", url: "https://taku910.github.io/mecab/" },
  { name: "Plus Jakarta Sans", detail: "应用界面字体，SIL Open Font License 1.1。", url: "https://fonts.google.com/specimen/Plus+Jakarta+Sans" },
  { name: "Source Serif 4", detail: "阅读正文衬线字体，SIL Open Font License 1.1。", url: "https://fonts.google.com/specimen/Source+Serif+4" },
  { name: "Inter", detail: "标签与数字字体，SIL Open Font License 1.1。", url: "https://fonts.google.com/specimen/Inter" },
];

async function openExternal(url: string) {
  try { await openUrl(url); }
  catch (error) { message.error(`无法打开链接：${String(error)}`); }
}

async function focusRequestedSection() {
  const section = typeof route.query.section === "string" ? route.query.section : "";
  if (!section) return;
  await nextTick();
  document.getElementById(section)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

onMounted(async () => {
  void focusRequestedSection();
  void loadAiConfiguration();
  unlisten = await onDictionaryInstallProgress((value) => {
    progress.value = { ...progress.value, [value.dictionaryId]: value };
  });
  try {
    resources.value = await listDictionaryResources();
  } catch (error) {
    catalogError.value = String(error);
  } finally {
    loading.value = false;
  }
  await refreshCatalog();
});

watch(() => route.query.section, () => void focusRequestedSection());

onBeforeUnmount(() => unlisten?.());

async function loadAiConfiguration() {
  aiLoading.value = true;
  aiError.value = null;
  try {
    const current = await getAiSettings();
    aiDraft.value = {
      baseUrl: current.baseUrl,
      model: current.model,
      noAuth: current.noAuth,
      apiKey: "",
    };
    aiHasApiKey.value = current.hasApiKey;
    aiConnectionState.value = isAiSettingsReady(aiDraft.value) ? "unverified" : "unconfigured";
  } catch (error) {
    aiError.value = `读取 AI 配置失败：${String(error)}`;
  } finally {
    aiLoading.value = false;
  }
}

function markAiUnverified() {
  void nextTick(() => {
    aiTestResult.value = null;
    aiError.value = null;
    aiConnectionState.value = aiReady.value ? "unverified" : "unconfigured";
  });
}

function setNoAuth(value: boolean) {
  const apply = () => {
    aiDraft.value.noAuth = value;
    if (value) aiDraft.value.apiKey = "";
    markAiUnverified();
  };

  if (value && aiHasApiKey.value) {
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

async function saveAiConfiguration() {
  aiSaving.value = true;
  aiError.value = null;
  try {
    const saved = await saveAiSettings(toAiSettingsInput(aiDraft.value));
    aiDraft.value = {
      baseUrl: saved.baseUrl,
      model: saved.model,
      noAuth: saved.noAuth,
      apiKey: "",
    };
    aiHasApiKey.value = saved.hasApiKey;
    aiTestResult.value = null;
    aiConnectionState.value = "unverified";
    message.success("AI 配置已保存");
  } catch (error) {
    aiError.value = `保存失败：${String(error)}`;
  } finally {
    aiSaving.value = false;
  }
}

async function runAiConnectionTest() {
  aiTesting.value = true;
  aiError.value = null;
  aiTestResult.value = null;
  aiConnectionState.value = "testing";
  try {
    const result = await testAiConnection(toAiSettingsInput(aiDraft.value));
    aiTestResult.value = result;
    aiConnectionState.value = result.ok ? "success" : "error";
    if (result.ok) message.success("AI 服务连接成功");
  } catch (error) {
    aiConnectionState.value = "error";
    aiError.value = `连接测试失败：${String(error)}`;
  } finally {
    aiTesting.value = false;
  }
}

async function refreshCatalog() {
  refreshing.value = true;
  catalogError.value = null;
  try {
    resources.value = await refreshDictionaryCatalog();
  } catch (error) {
    catalogError.value = String(error);
  } finally {
    refreshing.value = false;
  }
}

async function install(resource: DictionaryResource) {
  setBusy(resource.id, true);
  try {
    await installDictionary(resource.id);
    resources.value = await listDictionaryResources();
    message.success(resource.installed ? "词典已更新" : "词典已安装");
  } catch (error) {
    if (!String(error).includes("cancelled")) message.error(String(error));
  } finally {
    setBusy(resource.id, false);
    const next = { ...progress.value };
    delete next[resource.id];
    progress.value = next;
  }
}

async function cancel(resource: DictionaryResource) {
  await cancelDictionaryInstall(resource.id);
}

function confirmRemove(resource: DictionaryResource) {
  dialog.warning({
    title: "删除词典",
    content: `删除 ${resource.displayName} 后，日语分词将不可用。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: () => remove(resource),
  });
}

async function remove(resource: DictionaryResource) {
  setBusy(resource.id, true);
  try {
    await removeDictionary(resource.id);
    resources.value = await listDictionaryResources();
    message.success("词典已删除");
  } catch (error) {
    message.error(String(error));
  } finally {
    setBusy(resource.id, false);
  }
}

function setBusy(id: string, value: boolean) {
  const next = new Set(busy.value);
  value ? next.add(id) : next.delete(id);
  busy.value = next;
}

</script>

<template>
  <div class="settings-route route-view">
    <header><h1 class="view-title">设置</h1><p class="view-description">管理界面外观、AI 服务、离线语言资源与应用数据来源。</p></header>
  <div class="settings-view">
    <section id="appearance" class="settings-section">
      <div class="section-head">
        <div>
          <h2>外观</h2>
          <p>界面主题</p>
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
    </section>

    <section id="ai" class="settings-section ai-section">
      <div class="section-head">
        <div>
          <h2>AI 服务</h2>
          <p>单一 OpenAI-compatible 配置</p>
        </div>
        <NTag size="small" :type="aiStatus.type" :bordered="false">
          {{ aiStatus.label }}
        </NTag>
      </div>

      <div v-if="aiLoading" class="ai-loading">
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
              v-model:value="aiDraft.baseUrl"
              placeholder="例如 https://api.example.com/v1"
              clearable
              @update:value="markAiUnverified"
            />
            <small>默认追加 <code>/chat/completions</code>；也接受完整 endpoint。请保留服务所需的版本路径。</small>
          </label>

          <label class="setting-field">
            <span class="field-label">模型</span>
            <NInput
              v-model:value="aiDraft.model"
              placeholder="由服务商提供的模型 ID"
              clearable
              @update:value="markAiUnverified"
            />
          </label>

          <div class="auth-mode-row">
            <div>
              <span class="field-label">无需鉴权</span>
              <small>用于 Ollama 等不要求 Bearer Token 的本地服务。</small>
            </div>
            <NSwitch :value="aiDraft.noAuth" @update:value="setNoAuth" />
          </div>

          <label v-if="!aiDraft.noAuth" class="setting-field setting-field--wide">
            <span class="field-label">API Key</span>
            <NInput
              v-model:value="aiDraft.apiKey"
              type="password"
              show-password-on="click"
              :placeholder="aiKeyPlaceholder"
              @update:value="markAiUnverified"
            />
            <small>{{ aiHasApiKey ? "已有 Key；留空会沿用，输入新值会覆盖。" : "尚未保存 Key。" }}</small>
          </label>
        </div>

        <NAlert v-if="aiError" type="error" :show-icon="false" class="ai-result">
          {{ aiError }}
        </NAlert>
        <NAlert
          v-else-if="aiTestResult"
          :type="aiTestResult.ok ? 'success' : 'error'"
          :show-icon="false"
          class="ai-result"
        >
          {{ aiTestResult.message }} · {{ aiTestResult.latencyMs }} ms
          <template v-if="aiTestResult.model"> · {{ aiTestResult.model }}</template>
        </NAlert>

        <div class="ai-actions">
          <NButton
            secondary
            :loading="aiTesting"
            :disabled="!aiReady || aiSaving"
            @click="runAiConnectionTest"
          >
            测试连接
          </NButton>
          <NButton
            type="primary"
            :loading="aiSaving"
            :disabled="!aiReady || aiTesting"
            @click="saveAiConfiguration"
          >
            保存配置
          </NButton>
        </div>
        <p class="ai-test-note">测试使用当前表单草稿并发送一次最小对话请求，可能产生极少量 token；测试不会自动保存配置。</p>
      </div>
    </section>

    <section id="resources" class="settings-section resource-section">
      <div class="section-head">
        <div>
          <h2>语言资源</h2>
          <p>已安装词典与可用更新</p>
        </div>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              circle
              :loading="refreshing"
              aria-label="刷新词典目录"
              @click="refreshCatalog"
            >
              <template #icon><RefreshCw :size="17" /></template>
            </NButton>
          </template>
          刷新词典目录
        </NTooltip>
      </div>

      <NAlert v-if="catalogError" type="warning" :show-icon="false" class="catalog-error">
        {{ catalogError }}
      </NAlert>

      <div v-if="loading" class="resource-loading">
        <NSkeleton text :repeat="3" />
      </div>

      <NEmpty
        v-else-if="!hasResources"
        size="small"
        description="暂无可用语言资源"
        class="resource-empty"
      />

      <div v-else class="resource-list">
        <article v-for="resource in resources" :key="resource.id" class="resource-row">
          <div class="resource-main">
            <div class="resource-title-line">
              <h3>{{ resource.displayName }}</h3>
              <NTag v-if="resource.updateAvailable" size="small" type="warning" :bordered="false">
                可更新
              </NTag>
              <NTag v-else-if="resource.installed" size="small" type="success" :bordered="false">
                <template #icon><CheckCircle2 :size="13" /></template>
                已安装
              </NTag>
              <NTag v-else size="small" :bordered="false">未安装</NTag>
            </div>
            <div class="resource-meta">
              <span>{{ resource.language.toUpperCase() }}</span>
              <span>{{ resource.kind === "tokenizer" ? "分词" : "释义" }}</span>
              <span>{{ resource.installed?.version ?? resource.version }}</span>
              <span>{{ formatBytes(resource.installedBytes) }}</span>
              <button class="license-link" type="button" @click="openExternal(resource.licenseUrl)">
                {{ resource.licenseName }}
                <ExternalLink :size="13" />
              </button>
            </div>

            <div v-if="progress[resource.id]" class="install-progress">
              <NProgress
                type="line"
                :percentage="progressPercent(progress[resource.id])"
                :show-indicator="false"
                :status="progress[resource.id].phase === 'complete' ? 'success' : 'default'"
                processing
              />
              <span>{{ phaseLabel(progress[resource.id]) }}</span>
            </div>
          </div>

          <div class="resource-actions">
            <NButton
              v-if="resourceAction(resource, progress[resource.id]) === 'cancel'"
              secondary
              size="small"
              @click="cancel(resource)"
            >
              <template #icon><X :size="15" /></template>
              取消
            </NButton>
            <NButton
              v-else-if="['install', 'update'].includes(resourceAction(resource, undefined))"
              type="primary"
              secondary
              size="small"
              :loading="busy.has(resource.id)"
              @click="install(resource)"
            >
              <template #icon><Download :size="15" /></template>
              {{ resourceAction(resource, undefined) === "update" ? "更新" : "安装" }}
            </NButton>
            <NTooltip v-if="resource.installed && !progress[resource.id]">
              <template #trigger>
                <NButton
                  quaternary
                  circle
                  size="small"
                  type="error"
                  :disabled="busy.has(resource.id)"
                  aria-label="删除词典"
                  @click="confirmRemove(resource)"
                >
                  <template #icon><Trash2 :size="16" /></template>
                </NButton>
              </template>
              删除词典
            </NTooltip>
          </div>
        </article>
      </div>
    </section>
    <section id="about" class="settings-section about-section">
      <div class="section-head">
        <div><h2>关于与数据来源</h2><p>SuzuRead {{ appVersion }}，离线优先的阅读与翻译工具</p></div>
        <span class="version-badge">v{{ appVersion }}</span>
      </div>
      <div class="source-list">
        <article v-for="source in sourceLinks" :key="source.name" class="source-row">
          <div><h3>{{ source.name }}</h3><p>{{ source.detail }}</p></div>
          <button type="button" :aria-label="`打开 ${source.name} 官方页面`" @click="openExternal(source.url)"><ExternalLink :size="15" /></button>
        </article>
      </div>
      <p class="license-note">随应用打包的字体许可证位于 <code>src/assets/fonts</code>。词典数据版权归各自项目与贡献者所有。</p>
    </section>
  </div>
  </div>
</template>

<style scoped>
.settings-route > header { margin-bottom: 28px; }
.settings-view {
  display: grid;
  gap: 34px;
  max-width: 860px;
}
.settings-section { scroll-margin-top: 22px; }

.settings-section {
  border-top: 1px solid var(--n-border-color, #d8d8d2);
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  min-height: 76px;
  padding: 18px 2px;
}

.section-head h2,
.resource-row h3 {
  margin: 0;
  letter-spacing: 0;
}
.version-badge { border-radius: 6px; padding: 5px 8px; color: var(--accent-hover); background: var(--accent-soft); font: 10px var(--font-label); }
.source-list { border-top: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent); }
.source-row { min-height: 82px; display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 16px; border-bottom: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent); padding: 15px 2px; }
.source-row h3 { margin: 0; font-size: 14px; }
.source-row p { margin: 5px 0 0; color: var(--n-text-color-3); font-size: 11px; line-height: 1.55; }
.source-row button { width: 32px; height: 32px; display: grid; place-items: center; border: 1px solid var(--border); border-radius: 7px; color: var(--text-muted); background: var(--surface-raised); cursor: pointer; }
.source-row button:hover { border-color: var(--accent); color: var(--accent); }
.license-note { margin: 14px 0 0; color: var(--text-faint); font-size: 11px; line-height: 1.6; }
.license-note code { font-family: var(--font-label); }

.section-head h2 {
  font-size: 16px;
  font-weight: 650;
}

.section-head p {
  margin: 4px 0 0;
  color: var(--n-text-color-3, #777);
  font-size: 13px;
}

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

.catalog-error {
  margin: 0 0 14px;
}

.resource-loading,
.resource-empty {
  padding: 28px 2px;
  border-top: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent);
}

.resource-list {
  border-top: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent);
}

.resource-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 24px;
  align-items: center;
  min-height: 112px;
  padding: 20px 2px;
  border-bottom: 1px solid color-mix(in srgb, var(--n-border-color, #d8d8d2) 68%, transparent);
}

.resource-main {
  min-width: 0;
}

.resource-title-line,
.resource-meta,
.resource-actions,
.license-link {
  display: flex;
  align-items: center;
}

.resource-title-line {
  gap: 9px;
}

.resource-row h3 {
  font-size: 15px;
  font-weight: 650;
}

.resource-meta {
  flex-wrap: wrap;
  gap: 0;
  margin-top: 8px;
  color: var(--n-text-color-3, #777);
  font-size: 12px;
}

.resource-meta > * + *::before {
  content: "·";
  margin: 0 8px;
  color: var(--n-text-color-disabled, #aaa);
}

.license-link {
  gap: 4px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
}

.license-link:hover {
  color: #d98c5f;
}

.resource-actions {
  gap: 6px;
  min-width: 88px;
  justify-content: flex-end;
}

.install-progress {
  display: grid;
  grid-template-columns: minmax(120px, 280px) auto;
  align-items: center;
  gap: 10px;
  margin-top: 13px;
  color: var(--n-text-color-3, #777);
  font-size: 12px;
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

  .resource-row {
    grid-template-columns: 1fr;
    gap: 14px;
  }

  .resource-actions {
    justify-content: flex-start;
  }

  .install-progress {
    grid-template-columns: 1fr;
  }
}
</style>
