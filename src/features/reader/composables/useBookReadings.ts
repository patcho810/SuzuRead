import { computed, getCurrentScope, onScopeDispose, ref, watch, type Ref } from "vue";
import {
  getBookReadings,
  saveBookTerm,
  deleteBookTerm,
  saveReadingCorrection,
  deleteReadingCorrection,
  type BookReadings,
  type BookTermInput,
  type CorrectionInput,
} from "../../../api/readings";

export interface BookReadingsApi {
  get: typeof getBookReadings;
  saveTerm: typeof saveBookTerm;
  deleteTerm: typeof deleteBookTerm;
  saveCorrection: typeof saveReadingCorrection;
  deleteCorrection: typeof deleteReadingCorrection;
}
const defaultApi: BookReadingsApi = {
  get: getBookReadings,
  saveTerm: saveBookTerm,
  deleteTerm: deleteBookTerm,
  saveCorrection: saveReadingCorrection,
  deleteCorrection: deleteReadingCorrection,
};

export function useBookReadings(
  libraryId: Ref<string>,
  onError: (message: string) => void,
  api = defaultApi,
) {
  const data = ref<BookReadings>({ terms: [], corrections: [] });
  const loading = ref(false);
  const saving = ref(false);
  const error = ref<string | null>(null);
  const ready = ref(false);
  const busy = computed(() => loading.value || saving.value);
  let generation = 0;

  async function load() {
    const current = ++generation;
    data.value = { terms: [], corrections: [] };
    loading.value = true;
    saving.value = false;
    ready.value = false;
    error.value = null;
    if (!libraryId.value) {
      loading.value = false;
      return;
    }
    try {
      const result = await api.get(libraryId.value);
      if (current === generation) {
        data.value = result;
        ready.value = true;
      }
    } catch (cause) {
      if (current === generation) report(cause);
    } finally {
      if (current === generation) loading.value = false;
    }
  }
  function report(cause: unknown) {
    error.value = `读音与词表操作失败：${String(cause)}`;
    onError(error.value);
  }
  async function mutate(operation: (id: string) => Promise<BookReadings>) {
    if (busy.value || !ready.value) return false;
    const current = generation;
    saving.value = true;
    error.value = null;
    try {
      const result = await operation(libraryId.value);
      if (current !== generation) return false;
      data.value = result;
      return true;
    } catch (cause) {
      if (current === generation) report(cause);
      return false;
    } finally {
      if (current === generation) saving.value = false;
    }
  }
  const unwatch = watch(libraryId, () => void load(), { immediate: true, flush: "sync" });
  if (getCurrentScope())
    onScopeDispose(() => {
      generation += 1;
      unwatch();
    });
  return {
    data,
    loading,
    saving,
    busy,
    ready,
    error,
    reload: () => {
      if (!busy.value) return load();
    },
    saveTerm: (input: BookTermInput) => mutate((id) => api.saveTerm(id, input)),
    deleteTerm: (termId: number) => mutate((id) => api.deleteTerm(id, termId)),
    saveCorrection: (input: CorrectionInput) => mutate((id) => api.saveCorrection(id, input)),
    deleteCorrection: (correctionId: number) =>
      mutate((id) => api.deleteCorrection(id, correctionId)),
  };
}
