import { afterEach, describe, expect, it, vi } from "vitest";
import { effectScope } from "vue";
import type { HistoryPage, HistoryRecord } from "../../api/history";
import { useQueryHistory, type HistoryApi } from "./useQueryHistory";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: Error) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
const row = (id: number) => ({ id, text: `词${id}` }) as HistoryRecord;
const scopes: ReturnType<typeof effectScope>[] = [];
function setup(
  list = vi.fn<HistoryApi["list"]>().mockResolvedValue({ items: [], nextCursor: null }),
) {
  const api = { list, remove: vi.fn<HistoryApi["remove"]>().mockResolvedValue(undefined) };
  const scope = effectScope();
  scopes.push(scope);
  return { api, state: scope.run(() => useQueryHistory(api))! };
}
async function flush() {
  for (let i = 0; i < 6; i += 1) await Promise.resolve();
}
afterEach(() => {
  scopes.splice(0).forEach((scope) => scope.stop());
  vi.useRealTimers();
});

describe("query history", () => {
  it("ignores a previous search even during the debounce window", async () => {
    vi.useFakeTimers();
    const old = deferred<HistoryPage>();
    const list = vi
      .fn<HistoryApi["list"]>()
      .mockReturnValueOnce(old.promise)
      .mockResolvedValue({ items: [row(2)], nextCursor: null });
    const { state } = setup(list);
    state.query.value = "new";
    old.resolve({ items: [row(1)], nextCursor: null });
    await flush();
    expect(state.items.value).toEqual([]);
    expect(state.loading.value).toBe(true);
    await vi.advanceTimersByTimeAsync(250);
    expect(state.items.value.map((item) => item.id)).toEqual([2]);
    expect(list).toHaveBeenLastCalledWith(expect.objectContaining({ query: "new" }));
  });

  it("keeps the cursor and existing rows when loading more fails", async () => {
    const { api, state } = setup(
      vi
        .fn<HistoryApi["list"]>()
        .mockResolvedValueOnce({ items: [row(3)], nextCursor: 3 })
        .mockRejectedValueOnce(new Error("offline"))
        .mockResolvedValueOnce({ items: [row(2)], nextCursor: null }),
    );
    await flush();
    await state.loadMore();
    expect(state.items.value.map((item) => item.id)).toEqual([3]);
    expect(state.nextCursor.value).toBe(3);
    expect(state.error.value).toContain("offline");
    await state.loadMore();
    expect(api.list).toHaveBeenLastCalledWith(expect.objectContaining({ beforeId: 3 }));
    expect(state.items.value.map((item) => item.id)).toEqual([3, 2]);
    expect(state.error.value).toBeNull();
  });

  it("does not resurrect a deleted record from an older in-flight list", async () => {
    const request = deferred<HistoryPage>();
    const { state } = setup(vi.fn<HistoryApi["list"]>().mockReturnValue(request.promise));
    await state.remove(1);
    request.resolve({ items: [row(1), row(2)], nextCursor: null });
    await flush();
    expect(state.items.value.map((item) => item.id)).toEqual([2]);
  });

  it("keeps records visible if deleting fails", async () => {
    const { api, state } = setup(
      vi.fn<HistoryApi["list"]>().mockResolvedValue({ items: [row(1)], nextCursor: null }),
    );
    await flush();
    api.remove.mockRejectedValueOnce(new Error("locked"));
    await state.remove(1);
    expect(state.items.value).toHaveLength(1);
    expect(state.error.value).toContain("locked");
    expect(state.removing.value.size).toBe(0);
    await state.retry();
    expect(api.remove).toHaveBeenCalledTimes(2);
    expect(state.items.value).toEqual([]);
    expect(state.error.value).toBeNull();
  });

  it("invalidates paginated results when changing kind", async () => {
    vi.useFakeTimers();
    const pending = deferred<HistoryPage>();
    const { state } = setup(
      vi
        .fn<HistoryApi["list"]>()
        .mockResolvedValueOnce({ items: [row(5)], nextCursor: 5 })
        .mockReturnValueOnce(pending.promise)
        .mockResolvedValue({ items: [row(7)], nextCursor: null }),
    );
    await flush();
    void state.loadMore();
    state.kind.value = "word";
    pending.resolve({ items: [row(4)], nextCursor: null });
    await flush();
    expect(state.items.value).toEqual([]);
    await vi.advanceTimersByTimeAsync(250);
    expect(state.items.value.map((item) => item.id)).toEqual([7]);
  });
});
