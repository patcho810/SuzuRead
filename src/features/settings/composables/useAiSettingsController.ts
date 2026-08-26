import { computed, nextTick, ref } from "vue";
import {
  getAiSettings,
  saveAiSettings,
  testAiConnection,
  type AiConnectionTestResult,
  type AiSettings,
  type AiSettingsInput,
} from "../../../api/ai";
import {
  aiStatusMeta,
  isAiSettingsReady,
  toAiSettingsInput,
  type AiConnectionState,
  type AiSettingsDraft,
} from "../aiSettings";

export interface AiSettingsApi {
  get(): Promise<AiSettings>;
  save(input: AiSettingsInput): Promise<AiSettings>;
  test(input: AiSettingsInput): Promise<AiConnectionTestResult>;
}

const defaultApi: AiSettingsApi = {
  get: getAiSettings,
  save: saveAiSettings,
  test: testAiConnection,
};

function emptyDraft(): AiSettingsDraft {
  return { baseUrl: "", model: "", noAuth: false, apiKey: "" };
}

/**
 * 管理 AI 配置草稿与异步状态，但不负责 toast/dialog。
 * 这样状态机可以独立测试，也不会与具体 UI 组件库绑定。
 */
export function useAiSettingsController(api: AiSettingsApi = defaultApi) {
  const draft = ref<AiSettingsDraft>(emptyDraft());
  const hasApiKey = ref(false);
  const loading = ref(true);
  const saving = ref(false);
  const testing = ref(false);
  const error = ref<string | null>(null);
  const testResult = ref<AiConnectionTestResult | null>(null);
  const connectionState = ref<AiConnectionState>("unconfigured");

  const ready = computed(() => isAiSettingsReady(draft.value));
  const status = computed(() => aiStatusMeta(connectionState.value));
  const keyPlaceholder = computed(() =>
    hasApiKey.value ? "已安全保存；留空表示不修改" : "输入 API Key",
  );

  function applySettings(settings: AiSettings) {
    draft.value = {
      baseUrl: settings.baseUrl,
      model: settings.model,
      noAuth: settings.noAuth,
      apiKey: "",
    };
    hasApiKey.value = settings.hasApiKey;
  }

  async function load() {
    loading.value = true;
    error.value = null;
    try {
      const current = await api.get();
      applySettings(current);
      connectionState.value = ready.value ? "unverified" : "unconfigured";
    } catch (cause) {
      error.value = `读取 AI 配置失败：${String(cause)}`;
    } finally {
      loading.value = false;
    }
  }

  function markUnverified() {
    // v-model 与 update 回调处于同一轮更新，延后一拍才能依据最新草稿判断完整性。
    void nextTick(() => {
      testResult.value = null;
      error.value = null;
      connectionState.value = ready.value ? "unverified" : "unconfigured";
    });
  }

  function applyNoAuth(value: boolean) {
    draft.value.noAuth = value;
    if (value) draft.value.apiKey = "";
    markUnverified();
  }

  async function save(): Promise<boolean> {
    saving.value = true;
    error.value = null;
    try {
      const saved = await api.save(toAiSettingsInput(draft.value));
      applySettings(saved);
      testResult.value = null;
      connectionState.value = "unverified";
      return true;
    } catch (cause) {
      error.value = `保存失败：${String(cause)}`;
      return false;
    } finally {
      saving.value = false;
    }
  }

  async function test(): Promise<boolean> {
    testing.value = true;
    error.value = null;
    testResult.value = null;
    connectionState.value = "testing";
    try {
      const result = await api.test(toAiSettingsInput(draft.value));
      testResult.value = result;
      connectionState.value = result.ok ? "success" : "error";
      return result.ok;
    } catch (cause) {
      connectionState.value = "error";
      error.value = `连接测试失败：${String(cause)}`;
      return false;
    } finally {
      testing.value = false;
    }
  }

  return {
    draft,
    hasApiKey,
    loading,
    saving,
    testing,
    error,
    testResult,
    ready,
    status,
    keyPlaceholder,
    load,
    markUnverified,
    applyNoAuth,
    save,
    test,
  };
}
