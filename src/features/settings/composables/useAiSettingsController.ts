import { computed, ref } from "vue";
import {
  deleteAiService,
  getAiRoles,
  listAiServices,
  saveAiRoles,
  saveAiService,
  testAiService,
  type AiConnectionTestResult,
  type AiRole,
  type AiRoles,
  type AiService,
  type AiServiceInput,
} from "../../../api/ai";
import {
  draftOf,
  isServiceDraftReady,
  newServiceDraft,
  toServiceInput,
  type AiConnectionState,
  type AiServiceDraft,
} from "../aiSettings";

export interface AiSettingsApi {
  list(): Promise<AiService[]>;
  save(input: AiServiceInput): Promise<AiService>;
  remove(serviceId: string): Promise<void>;
  test(input: AiServiceInput): Promise<AiConnectionTestResult>;
  getRoles(): Promise<AiRoles>;
  saveRoles(roles: AiRoles): Promise<AiRoles>;
}

const defaultApi: AiSettingsApi = {
  list: listAiServices,
  save: saveAiService,
  remove: deleteAiService,
  test: testAiService,
  getRoles: getAiRoles,
  saveRoles: saveAiRoles,
};

/**
 * 管理服务列表、正在编辑的草稿与异步状态，但不负责 toast/dialog。
 * 这样状态机可以独立测试，也不会与具体 UI 组件库绑定。
 */
export function useAiSettingsController(api: AiSettingsApi = defaultApi) {
  const services = ref<AiService[]>([]);
  const roles = ref<AiRoles>({ chat: null, translate: null, organize: null });
  /** 打开中的表单；null 表示只显示列表。没有任何服务时直接是新建表单。 */
  const draft = ref<AiServiceDraft | null>(null);
  const loading = ref(true);
  const saving = ref(false);
  const testing = ref(false);
  const error = ref<string | null>(null);
  const testResult = ref<AiConnectionTestResult | null>(null);
  const connectionState = ref<AiConnectionState>("unverified");

  const ready = computed(() => draft.value !== null && isServiceDraftReady(draft.value));
  const editingService = computed(
    () => services.value.find((service) => service.id === draft.value?.id) ?? null,
  );
  const hasApiKey = computed(() => editingService.value?.hasApiKey ?? false);
  const keyPlaceholder = computed(() =>
    hasApiKey.value ? "已安全保存；留空表示不修改" : "输入 API Key",
  );

  function open(next: AiServiceDraft | null) {
    draft.value = next;
    error.value = null;
    testResult.value = null;
    connectionState.value = "unverified";
  }

  async function refresh() {
    [services.value, roles.value] = await Promise.all([api.list(), api.getRoles()]);
  }

  async function load() {
    loading.value = true;
    error.value = null;
    try {
      await refresh();
      open(services.value.length ? null : newServiceDraft());
    } catch (cause) {
      error.value = `读取 AI 配置失败：${String(cause)}`;
    } finally {
      loading.value = false;
    }
  }

  /** 打开某个服务的表单；再点一次收起。 */
  function edit(service: AiService) {
    open(draft.value?.id === service.id ? null : draftOf(service));
  }

  function addNew() {
    open(newServiceDraft());
  }

  function cancel() {
    open(null);
  }

  function markUnverified() {
    testResult.value = null;
    error.value = null;
    connectionState.value = "unverified";
  }

  function applyNoAuth(value: boolean) {
    if (!draft.value) return;
    draft.value.noAuth = value;
    if (value) draft.value.apiKey = "";
    markUnverified();
  }

  async function save(): Promise<boolean> {
    const submitted = draft.value;
    if (!submitted) return false;
    saving.value = true;
    error.value = null;
    try {
      const saved = await api.save(toServiceInput(submitted));
      await refresh();
      // Another form may have been opened meanwhile: only the one saved is replaced.
      if (draft.value === submitted) open(draftOf(saved));
      return true;
    } catch (cause) {
      error.value = `保存失败：${String(cause)}`;
      return false;
    } finally {
      saving.value = false;
    }
  }

  async function remove(serviceId: string): Promise<boolean> {
    error.value = null;
    try {
      await api.remove(serviceId);
      await refresh();
      if (!services.value.length) open(newServiceDraft());
      else if (draft.value?.id === serviceId) open(null);
      return true;
    } catch (cause) {
      error.value = `删除失败：${String(cause)}`;
      return false;
    }
  }

  let rolesVersion = 0;
  let rolesQueue: Promise<unknown> = Promise.resolve();
  /** Each choice shows at once and is saved after the ones before it, so none is lost. */
  async function setRole(role: AiRole, serviceId: string) {
    error.value = null;
    const next = { ...roles.value, [role]: serviceId };
    const version = ++rolesVersion;
    roles.value = next;
    const saving = rolesQueue.then(() => api.saveRoles(next));
    rolesQueue = saving.catch(() => undefined);
    try {
      const saved = await saving;
      if (version === rolesVersion) roles.value = saved;
    } catch (cause) {
      error.value = `保存用途失败：${String(cause)}`;
      if (version === rolesVersion) roles.value = await api.getRoles().catch(() => next);
    }
  }

  async function test(): Promise<boolean> {
    if (!draft.value) return false;
    const tested = draft.value;
    testing.value = true;
    error.value = null;
    testResult.value = null;
    connectionState.value = "testing";
    try {
      const result = await api.test(toServiceInput(tested));
      // 测试期间切换了表单：结果不属于现在这一个。
      if (draft.value !== tested) return false;
      testResult.value = result;
      connectionState.value = result.ok ? "success" : "error";
      return result.ok;
    } catch (cause) {
      if (draft.value !== tested) return false;
      connectionState.value = "error";
      error.value = `连接测试失败：${String(cause)}`;
      return false;
    } finally {
      testing.value = false;
    }
  }

  return {
    services,
    roles,
    draft,
    loading,
    saving,
    testing,
    error,
    testResult,
    connectionState,
    ready,
    editingService,
    hasApiKey,
    keyPlaceholder,
    load,
    edit,
    addNew,
    cancel,
    markUnverified,
    applyNoAuth,
    save,
    remove,
    setRole,
    test,
  };
}
