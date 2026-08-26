<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import {
  NAlert,
  NButton,
  NEmpty,
  NProgress,
  NSkeleton,
  NTag,
  NTooltip,
  useDialog,
  useMessage,
} from "naive-ui";
import { CheckCircle2, Download, ExternalLink, RefreshCw, Trash2, X } from "@lucide/vue";
import type { DictionaryResource } from "../../../api/dictionary";
import { openExternalUrl } from "../../../platform/externalLinks";
import { formatBytes, phaseLabel, progressPercent, resourceAction } from "../dictionaryView";
import { useDictionaryResources } from "../composables/useDictionaryResources";
import SettingsSection from "./SettingsSection.vue";

defineProps<{ open: boolean }>();
defineEmits<{ (event: "update:open", value: boolean): void }>();

const dialog = useDialog();
const message = useMessage();
const dictionaries = useDictionaryResources();

async function openExternal(url: string) {
  try {
    await openExternalUrl(url);
  } catch (cause) {
    message.error(`无法打开链接：${String(cause)}`);
  }
}

async function install(resource: DictionaryResource) {
  try {
    const outcome = await dictionaries.install(resource);
    if (outcome === "installed") message.success("词典已安装");
    if (outcome === "updated") message.success("词典已更新");
  } catch (cause) {
    message.error(String(cause));
  }
}

async function cancel(resource: DictionaryResource) {
  try {
    await dictionaries.cancel(resource);
  } catch (cause) {
    message.error(String(cause));
  }
}

function confirmRemove(resource: DictionaryResource) {
  dialog.warning({
    title: "删除词典",
    content: `删除 ${resource.displayName} 后，日语分词将不可用。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await dictionaries.remove(resource);
        message.success("词典已删除");
      } catch (cause) {
        message.error(String(cause));
      }
    },
  });
}

onMounted(() => void dictionaries.initialize());
onBeforeUnmount(dictionaries.dispose);
</script>

<template>
  <SettingsSection
    id="resources"
    title="语言资源"
    description="已安装词典与可用更新"
    :open="open"
    @update:open="$emit('update:open', $event)"
  >
    <template #action>
      <NTooltip>
        <template #trigger>
          <NButton
            quaternary
            circle
            :loading="dictionaries.refreshing.value"
            aria-label="刷新词典目录"
            @click="dictionaries.refresh"
          >
            <template #icon><RefreshCw :size="17" /></template>
          </NButton>
        </template>
        刷新词典目录
      </NTooltip>
    </template>

    <NAlert
      v-if="dictionaries.catalogError.value"
      type="warning"
      :show-icon="false"
      class="catalog-error"
    >
      {{ dictionaries.catalogError.value }}
    </NAlert>

    <div v-if="dictionaries.loading.value" class="resource-loading">
      <NSkeleton text :repeat="3" />
    </div>
    <NEmpty
      v-else-if="!dictionaries.hasResources.value"
      size="small"
      description="暂无可用语言资源"
      class="resource-empty"
    />
    <div v-else class="resource-list">
      <article
        v-for="resource in dictionaries.resources.value"
        :key="resource.id"
        class="resource-row"
      >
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

          <div v-if="dictionaries.progress.value[resource.id]" class="install-progress">
            <NProgress
              type="line"
              :percentage="progressPercent(dictionaries.progress.value[resource.id])"
              :show-indicator="false"
              :status="
                dictionaries.progress.value[resource.id].phase === 'complete'
                  ? 'success'
                  : 'default'
              "
              processing
            />
            <span>{{ phaseLabel(dictionaries.progress.value[resource.id]) }}</span>
          </div>
        </div>

        <div class="resource-actions">
          <NButton
            v-if="resourceAction(resource, dictionaries.progress.value[resource.id]) === 'cancel'"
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
            :loading="dictionaries.busy.value.has(resource.id)"
            @click="install(resource)"
          >
            <template #icon><Download :size="15" /></template>
            {{ resourceAction(resource, undefined) === "update" ? "更新" : "安装" }}
          </NButton>
          <NTooltip v-if="resource.installed && !dictionaries.progress.value[resource.id]">
            <template #trigger>
              <NButton
                quaternary
                circle
                size="small"
                type="error"
                :disabled="dictionaries.busy.value.has(resource.id)"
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
  </SettingsSection>
</template>

<style scoped>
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
  min-height: 112px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 24px;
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
  margin: 0;
  font-size: 15px;
  font-weight: 650;
  letter-spacing: 0;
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
  min-width: 88px;
  justify-content: flex-end;
  gap: 6px;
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
