<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { NButton } from "naive-ui";
import {
  getLanguageCapabilities,
  installDictionary,
  installLocalDictionary,
  refreshDictionaryCatalog,
  onDictionaryInstallProgress,
  type LanguageCapability,
} from "../api/dictionary";
const props = defineProps<{ language: string }>();
const emit = defineEmits<{ capabilities: [entries: LanguageCapability[]] }>();
const entries = ref<LanguageCapability[]>([]);
const loading = ref(false);
const installing = ref(false);
const error = ref<string | null>(null);
let generation = 0;
let disposed = false;
let unlisten: (() => void) | undefined;
const primary = computed(() => props.language.toLowerCase().split(/[-_]/)[0]);
const selected = computed(() => entries.value.find((item) => item.language === primary.value));
const label = { ready: "可用", missing: "需安装", unsupported: "尚未支持" };
async function reload() {
  const current = ++generation;
  loading.value = true;
  error.value = null;
  try {
    const result = await getLanguageCapabilities();
    if (current === generation) {
      entries.value = result;
      emit("capabilities", result);
    }
  } catch (cause) {
    if (current === generation) error.value = `读取语言资源失败：${String(cause)}`;
  } finally {
    if (current === generation) loading.value = false;
  }
}
async function install(id: string) {
  if (installing.value) return;
  installing.value = true;
  error.value = null;
  try {
    if (id === "en-ecdict") await installLocalDictionary();
    else {
      await refreshDictionaryCatalog();
      await installDictionary(id);
    }
    await reload();
  } catch (cause) {
    error.value = `资源安装失败：${String(cause)}`;
  } finally {
    installing.value = false;
  }
}
onMounted(() => {
  void reload();
  void onDictionaryInstallProgress((event) => {
    if (event.phase === "complete") void reload();
  })
    .then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    })
    .catch(() => {});
});
onBeforeUnmount(() => {
  disposed = true;
  generation++;
  unlisten?.();
});
</script>
<template>
  <section
    class="language-capabilities"
    aria-label="语言辅助能力"
    :aria-busy="loading || installing"
  >
    <span v-if="loading">正在检查语言资源…</span>
    <template v-else-if="!error || selected">
      <div v-for="kind in ['tokenizer', 'lexicon'] as const" :key="kind" class="capability-row">
        <span>{{ kind === "tokenizer" ? "词语切分" : "离线释义" }}</span>
        <span
          >{{ selected?.[kind].name ?? "该语言" }} ·
          {{ label[selected?.[kind].status ?? "unsupported"] }}</span
        >
        <NButton
          v-if="selected?.[kind].status === 'missing' && selected[kind].resourceId"
          size="tiny"
          :loading="installing"
          @click="install(selected![kind].resourceId!)"
        >
          {{ primary === "en" ? "安装本地词典包" : "安装" }}
        </NButton>
      </div>
      <p v-if="primary === 'en' && selected?.lexicon.status === 'missing'">
        选择 SuzuRead 的 ECDICT ZIP 资源包；安装后可断网查词。
      </p>
    </template>
    <div v-if="error" class="capability-error" role="alert">
      {{ error }}
      <NButton size="tiny" :disabled="loading || installing" @click="reload">重试</NButton>
    </div>
    <p>缺少资源也能按句阅读。AI 解析在你主动提问时运行。</p>
  </section>
</template>
<style scoped>
.language-capabilities {
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.7;
}
.capability-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 16px;
  padding: 6px 0;
}
.capability-row > span:first-child {
  color: var(--text);
  min-width: 64px;
}
.language-capabilities p {
  margin: 8px 0 0;
}
.capability-error {
  color: var(--danger);
  overflow-wrap: anywhere;
}
</style>
