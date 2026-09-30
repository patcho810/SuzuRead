import { computed, ref } from "vue";
import {
  cancelDictionaryInstall,
  installDictionary,
  listDictionaryResources,
  onDictionaryInstallProgress,
  refreshDictionaryCatalog,
  removeDictionary,
  type DictionaryInstallProgress,
  type DictionaryResource,
} from "../../../api/dictionary";

export interface DictionaryResourcesApi {
  list(): Promise<DictionaryResource[]>;
  refresh(): Promise<DictionaryResource[]>;
  install(id: string): Promise<DictionaryResource>;
  cancel(id: string): Promise<boolean>;
  remove(id: string): Promise<void>;
  onProgress(handler: (progress: DictionaryInstallProgress) => void): Promise<() => void>;
}

const defaultApi: DictionaryResourcesApi = {
  list: listDictionaryResources,
  refresh: refreshDictionaryCatalog,
  install: installDictionary,
  cancel: cancelDictionaryInstall,
  remove: removeDictionary,
  onProgress: onDictionaryInstallProgress,
};

export type InstallOutcome = "installed" | "updated" | "cancelled";

/** 词典目录与安装任务的生命周期由同一个 controller 管理，避免页面散落订阅清理逻辑。 */
export function useDictionaryResources(api: DictionaryResourcesApi = defaultApi) {
  const resources = ref<DictionaryResource[]>([]);
  const progress = ref<Record<string, DictionaryInstallProgress>>({});
  const busy = ref(new Set<string>());
  const loading = ref(true);
  const refreshing = ref(false);
  const catalogError = ref<string | null>(null);
  let unlisten: (() => void) | null = null;

  const hasResources = computed(() => resources.value.length > 0);

  function setBusy(id: string, value: boolean) {
    const next = new Set(busy.value);
    if (value) next.add(id);
    else next.delete(id);
    busy.value = next;
  }

  function clearProgress(id: string) {
    const next = { ...progress.value };
    delete next[id];
    progress.value = next;
  }

  async function reload() {
    resources.value = await api.list();
  }

  async function refresh() {
    refreshing.value = true;
    catalogError.value = null;
    try {
      resources.value = await api.refresh();
    } catch (cause) {
      catalogError.value = String(cause);
    } finally {
      refreshing.value = false;
    }
  }

  async function initialize() {
    try {
      unlisten = await api.onProgress((value) => {
        progress.value = { ...progress.value, [value.dictionaryId]: value };
      });
      await reload();
    } catch (cause) {
      catalogError.value = String(cause);
    } finally {
      loading.value = false;
    }
    await refresh();
  }

  function dispose() {
    unlisten?.();
    unlisten = null;
  }

  async function install(resource: DictionaryResource): Promise<InstallOutcome> {
    setBusy(resource.id, true);
    try {
      await api.install(resource.id);
      await reload();
      return resource.installed ? "updated" : "installed";
    } catch (cause) {
      if (String(cause).includes("cancelled")) return "cancelled";
      throw cause;
    } finally {
      setBusy(resource.id, false);
      clearProgress(resource.id);
    }
  }

  async function cancel(resource: DictionaryResource) {
    await api.cancel(resource.id);
  }

  async function remove(resource: DictionaryResource) {
    setBusy(resource.id, true);
    try {
      await api.remove(resource.id);
      await reload();
    } finally {
      setBusy(resource.id, false);
    }
  }

  return {
    resources,
    progress,
    busy,
    loading,
    refreshing,
    catalogError,
    hasResources,
    initialize,
    dispose,
    refresh,
    reload,
    install,
    cancel,
    remove,
  };
}
