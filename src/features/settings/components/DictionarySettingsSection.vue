<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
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
import { installLocalDictionary } from "../../../api/dictionary";
import { openExternalUrl } from "../../../platform/externalLinks";
import { formatBytes, phaseLabel, progressPercent, resourceAction } from "../dictionaryView";
import { useDictionaryResources } from "../composables/useDictionaryResources";
import SettingsSection from "./SettingsSection.vue";

defineProps<{ open: boolean }>();
defineEmits<{ (event: "update:open", value: boolean): void }>();

const dialog = useDialog();
const message = useMessage();
const dictionaries = useDictionaryResources();
const localInstalling = ref(false);
async function installLocal() {
  localInstalling.value = true;
  try {
    const result = await installLocalDictionary();
    if (result) {
      await dictionaries.reload();
      message.success("英语词典已安装，可离线查询");
    }
  } catch (cause) {
    message.error(`安装失败：${String(cause)}`);
  } finally {
    localInstalling.value = false;
  }
}

const tokenizers = computed(() =>
  dictionaries.resources.value.filter((r) => r.kind === "tokenizer"),
);
const lexicons = computed(() => dictionaries.resources.value.filter((r) => r.kind === "lexicon"));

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
  const isTokenizer = resource.kind === "tokenizer";
  dialog.warning({
    title: `删除${isTokenizer ? "分词器" : "词典"}`,
    content: `删除 ${resource.displayName} 后，${
      isTokenizer ? "日语分词与注音" : "离线查词释义"
    }将不可用。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await dictionaries.remove(resource);
        message.success(`${isTokenizer ? "分词器" : "词典"}已删除`);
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
    description="管理离线分词器、形态素词典与释义词典"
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
            <template #icon><RefreshCw :size="16" /></template>
          </NButton>
        </template>
        刷新资源目录
      </NTooltip>
    </template>

    <p>英语词边界切分已内置。安装 ECDICT 后可离线查询英汉释义和音标。</p>
    <NButton :loading="localInstalling" @click="installLocal">安装本地 ECDICT 词典包</NButton>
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
    <div v-else class="resource-groups">
      <!-- 分词器与形态素分析组 -->
      <section v-if="tokenizers.length" class="resource-group">
        <div class="group-header">
          <h4>分词器与形态素分析 (Tokenizers)</h4>
          <p>用于断词、注音标注与词形还原</p>
        </div>
        <div class="resource-list">
          <article v-for="resource in tokenizers" :key="resource.id" class="resource-row">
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
                <span class="meta-badge">{{ resource.language.toUpperCase() }}</span>
                <span>版本 {{ resource.installed?.version ?? resource.version }}</span>
                <span>占用 {{ formatBytes(resource.installedBytes) }}</span>
                <button
                  class="license-link"
                  type="button"
                  @click="openExternal(resource.licenseUrl)"
                >
                  {{ resource.licenseName }}
                  <ExternalLink :size="12" />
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
                v-if="
                  resourceAction(resource, dictionaries.progress.value[resource.id]) === 'cancel'
                "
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
                    aria-label="删除分词器"
                    @click="confirmRemove(resource)"
                  >
                    <template #icon><Trash2 :size="16" /></template>
                  </NButton>
                </template>
                删除分词器
              </NTooltip>
            </div>
          </article>
        </div>
      </section>

      <!-- 离线词典与释义组 -->
      <section v-if="lexicons.length" class="resource-group">
        <div class="group-header">
          <h4>离线词典与释义 (Lexicons)</h4>
          <p>用于点词释义、义项辨析与多语言翻译词条查询</p>
        </div>
        <div class="resource-list">
          <article v-for="resource in lexicons" :key="resource.id" class="resource-row">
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
                <span class="meta-badge">{{ resource.language.toUpperCase() }}</span>
                <span>版本 {{ resource.installed?.version ?? resource.version }}</span>
                <span>占用 {{ formatBytes(resource.installedBytes) }}</span>
                <button
                  class="license-link"
                  type="button"
                  @click="openExternal(resource.licenseUrl)"
                >
                  {{ resource.licenseName }}
                  <ExternalLink :size="12" />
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
                v-if="
                  resourceAction(resource, dictionaries.progress.value[resource.id]) === 'cancel'
                "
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
      </section>
    </div>
  </SettingsSection>
</template>

<style scoped>
.catalog-error {
  margin: 0 0 14px;
}

.resource-loading,
.resource-empty {
  padding: 24px 2px;
}

.resource-groups {
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.resource-group {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.group-header h4 {
  margin: 0;
  font-size: 13.5px;
  font-weight: 650;
  color: var(--text);
}

.group-header p {
  margin: 2px 0 0;
  color: var(--text-faint);
  font-size: 11.5px;
}

.resource-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.resource-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 16px;
  padding: 14px 16px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-muted);
  transition: border-color var(--transition-base);
}

.resource-row:hover {
  border-color: var(--border-strong);
}

.resource-main {
  min-width: 0;
}

.resource-title-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.resource-row h3 {
  margin: 0;
  font-size: 14px;
  font-weight: 650;
  color: var(--text);
}

.resource-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 0;
  margin-top: 6px;
  color: var(--text-muted);
  font-size: 12px;
}

.meta-badge {
  font: 10px var(--font-label);
  font-weight: 600;
  padding: 1px 5px;
  border-radius: var(--radius-xs);
  color: var(--accent);
  background: var(--accent-soft);
}

.resource-meta > * + *::before {
  content: "·";
  margin: 0 8px;
  color: var(--text-faint);
}

.license-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
  transition: color var(--transition-base);
}

.license-link:hover {
  color: var(--accent);
}

.resource-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

.install-progress {
  display: grid;
  grid-template-columns: minmax(120px, 260px) auto;
  align-items: center;
  gap: 10px;
  margin-top: 10px;
  color: var(--text-muted);
  font-size: 11.5px;
}

@media (max-width: 680px) {
  .resource-row {
    grid-template-columns: 1fr;
    gap: 12px;
  }
  .resource-actions {
    justify-content: flex-start;
  }
  .install-progress {
    grid-template-columns: 1fr;
  }
}
</style>
