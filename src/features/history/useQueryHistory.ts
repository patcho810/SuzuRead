import { onScopeDispose, ref, watch } from "vue";
import { deleteQueryHistory, listQueryHistory, type HistoryRecord } from "../../api/history";

/** Dictionary lookups, newest first; search is debounced and stale pages are dropped. */
export function useQueryHistory() {
  const query = ref("");
  const items = ref<HistoryRecord[]>([]);
  const nextCursor = ref<number | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  let generation = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function load(append = false) {
    const current = append ? generation : ++generation;
    loading.value = true;
    error.value = null;
    try {
      const page = await listQueryHistory({
        query: query.value.trim() || undefined,
        origin: "dictionary",
        beforeId: append ? (nextCursor.value ?? undefined) : undefined,
      });
      if (current !== generation) return;
      items.value = append ? [...items.value, ...page.items] : page.items;
      nextCursor.value = page.nextCursor;
    } catch (cause) {
      if (current === generation) error.value = `读取查词记录失败：${String(cause)}`;
    } finally {
      if (current === generation) loading.value = false;
    }
  }

  async function remove(id: number) {
    try {
      await deleteQueryHistory(id);
      items.value = items.value.filter((item) => item.id !== id);
    } catch (cause) {
      error.value = `删除失败：${String(cause)}`;
    }
  }

  watch(query, () => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => void load(), 250);
  });
  onScopeDispose(() => {
    generation++;
    if (timer) clearTimeout(timer);
  });
  void load();

  return {
    query,
    items,
    nextCursor,
    loading,
    error,
    reload: () => load(),
    loadMore: () => load(true),
    remove,
  };
}
