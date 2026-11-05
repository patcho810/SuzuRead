import { computed, onScopeDispose, ref, watch, type Ref } from "vue";
import { glossaryWorkspace, type GlossaryWorkspace } from "../../api/glossaries";
import { resolveGlossaries } from "./model/resolveGlossaries";

const CHANGE_EVENT = "suzuread-glossaries-changed";
export const notifyGlossariesChanged = () => window.dispatchEvent(new Event(CHANGE_EVENT));

export function useGlossaries(libraryId: Ref<string>) {
  const data = ref<GlossaryWorkspace>({ collections: [], linkedIds: [] });
  const error = ref<string | null>(null);
  const loading = ref(false);
  let generation = 0;
  async function reload() {
    const request = ++generation;
    if (!libraryId.value) {
      data.value = { collections: [], linkedIds: [] };
      loading.value = false;
      return;
    }
    loading.value = true;
    error.value = null;
    try {
      const workspace = await glossaryWorkspace(libraryId.value);
      if (request === generation) data.value = workspace;
    } catch (cause) {
      if (request === generation) error.value = String(cause);
    } finally {
      if (request === generation) loading.value = false;
    }
  }
  const resolved = computed(() => resolveGlossaries(data.value));
  watch(
    libraryId,
    () => {
      data.value = { collections: [], linkedIds: [] };
      void reload();
    },
    { immediate: true },
  );
  window.addEventListener(CHANGE_EVENT, reload);
  onScopeDispose(() => {
    generation++;
    window.removeEventListener(CHANGE_EVENT, reload);
  });
  return { data, resolved, error, loading, reload };
}
