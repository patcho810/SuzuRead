<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  NAlert,
  NButton,
  NButtonGroup,
  NEmpty,
  NProgress,
  NSkeleton,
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
import { formatBytes, phaseLabel, progressPercent, resourceAction } from "./dictionaryView";

const message = useMessage();
const dialog = useDialog();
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

onMounted(async () => {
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

onBeforeUnmount(() => unlisten?.());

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
  <div class="settings-view">
    <section class="settings-section">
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

    <section class="settings-section resource-section">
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
              <span>{{ resource.installed?.version ?? resource.version }}</span>
              <span>{{ formatBytes(resource.installedBytes) }}</span>
              <button class="license-link" type="button" @click="openUrl(resource.licenseUrl)">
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
  </div>
</template>

<style scoped>
.settings-view {
  display: grid;
  gap: 34px;
  max-width: 860px;
}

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

.section-head h2 {
  font-size: 16px;
  font-weight: 650;
}

.section-head p {
  margin: 4px 0 0;
  color: var(--n-text-color-3, #777);
  font-size: 13px;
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
