import { getCurrentScope, onScopeDispose, ref, watch } from "vue";
import {
  deleteQueryHistory,
  listQueryHistory,
  type HistoryFilter,
  type HistoryKind,
  type HistoryPage,
  type HistoryRecord,
} from "../../api/history";

export interface HistoryApi {
  list(filter: HistoryFilter): Promise<HistoryPage>;
  remove(id: number): Promise<void>;
}

/** 筛选立即作废旧请求，搜索输入防抖；分页失败保留已加载内容和游标。 */
export function useQueryHistory(
  api: HistoryApi = { list: listQueryHistory, remove: deleteQueryHistory },
) {
  const query = ref("");
  const kind = ref<HistoryKind | "all">("all");
  const items = ref<HistoryRecord[]>([]);
  const nextCursor = ref<number | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const removing = ref(new Set<number>());
  const removed = new Set<number>();
  let generation = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let retryAction: (() => Promise<void> | undefined) | null = null;

  async function fetchPage(append: boolean, current: number) {
    loading.value = true;
    error.value = null;
    const filter: HistoryFilter = {
      query: query.value.trim(),
      kind: kind.value === "all" ? undefined : kind.value,
      beforeId: append ? (nextCursor.value ?? undefined) : undefined,
    };
    try {
      const page = await api.list(filter);
      if (current !== generation) return;
      const existing = new Set(append ? items.value.map((item) => item.id) : []);
      const incoming = page.items.filter((item) => !removed.has(item.id) && !existing.has(item.id));
      items.value = append ? [...items.value, ...incoming] : incoming;
      nextCursor.value = page.nextCursor;
    } catch (cause) {
      if (current === generation) {
        error.value = `读取历史失败：${String(cause)}`;
        retryAction = () => fetchPage(append, generation);
      }
    } finally {
      if (current === generation) loading.value = false;
    }
  }

  function reload() {
    if (timer) clearTimeout(timer);
    timer = null;
    items.value = [];
    nextCursor.value = null;
    return fetchPage(false, ++generation);
  }

  function loadMore() {
    if (loading.value || nextCursor.value === null) return;
    return fetchPage(true, generation);
  }

  async function remove(id: number) {
    if (removing.value.has(id)) return;
    removing.value.add(id);
    error.value = null;
    try {
      await api.remove(id);
      removed.add(id);
      items.value = items.value.filter((item) => item.id !== id);
    } catch (cause) {
      error.value = `删除历史失败：${String(cause)}`;
      retryAction = () => remove(id);
    } finally {
      removing.value.delete(id);
    }
  }

  function retry() {
    if (!loading.value) return retryAction?.();
  }

  const unwatch = watch(
    [query, kind],
    () => {
      const current = ++generation;
      if (timer) clearTimeout(timer);
      items.value = [];
      nextCursor.value = null;
      error.value = null;
      loading.value = true;
      timer = setTimeout(() => {
        timer = null;
        void fetchPage(false, current);
      }, 250);
    },
    { flush: "sync" },
  );

  if (getCurrentScope())
    onScopeDispose(() => {
      generation += 1;
      if (timer) clearTimeout(timer);
      unwatch();
    });
  void reload();
  return {
    query,
    kind,
    items,
    nextCursor,
    loading,
    error,
    removing,
    reload,
    loadMore,
    remove,
    retry,
  };
}
