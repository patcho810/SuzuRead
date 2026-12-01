import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { effectScope } from "vue";
import type { HistoryRecord } from "../../api/history";

const list = vi.fn();
const remove = vi.fn();
vi.mock("../../api/history", () => ({
  listQueryHistory: (...args: unknown[]) => list(...args),
  deleteQueryHistory: (...args: unknown[]) => remove(...args),
}));

const { useQueryHistory } = await import("./useQueryHistory");

function record(id: number, text = `词${id}`): HistoryRecord {
  return {
    id,
    kind: "word",
    origin: "dictionary",
    text,
    lang: "ja",
    context: null,
    translation: `${text}\n释义${id}`,
    phonetic: null,
    libraryId: "book",
    projectId: null,
    sourceTitle: "书",
    chapterId: null,
    chapterTitle: null,
    chapterFile: null,
    blockId: null,
    sentenceId: null,
    createdAt: "2026-11-05T00:00:00Z",
  };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup() {
  const scope = effectScope();
  const history = scope.run(() => useQueryHistory())!;
  return { history, stop: () => scope.stop() };
}

beforeEach(() => {
  list.mockReset();
  remove.mockReset();
});
afterEach(() => vi.useRealTimers());

describe("lookup history", () => {
  it("lists only dictionary lookups and pages with the cursor", async () => {
    list.mockResolvedValueOnce({ items: [record(3), record(2)], nextCursor: 2 });
    const { history, stop } = setup();
    await flush();
    expect(list).toHaveBeenCalledWith(expect.objectContaining({ origin: "dictionary" }));
    list.mockResolvedValueOnce({ items: [record(1)], nextCursor: null });
    await history.loadMore();
    expect(list).toHaveBeenLastCalledWith(expect.objectContaining({ beforeId: 2 }));
    expect(history.items.value.map((item) => item.id)).toEqual([3, 2, 1]);
    expect(history.nextCursor.value).toBeNull();
    stop();
  });

  it("drops a stale search result that resolves late", async () => {
    vi.useFakeTimers();
    let resolveFirst!: (page: unknown) => void;
    list.mockResolvedValueOnce({ items: [], nextCursor: null });
    const { history, stop } = setup();
    await vi.runAllTimersAsync();
    list.mockReturnValueOnce(new Promise((resolve) => (resolveFirst = resolve)));
    history.query.value = "a";
    await vi.advanceTimersByTimeAsync(300);
    list.mockResolvedValueOnce({ items: [record(9, "b")], nextCursor: null });
    history.query.value = "b";
    await vi.advanceTimersByTimeAsync(300);
    resolveFirst({ items: [record(1, "a")], nextCursor: null });
    await vi.runAllTimersAsync();
    expect(history.items.value.map((item) => item.text)).toEqual(["b"]);
    stop();
  });

  it("keeps a record when deleting fails", async () => {
    list.mockResolvedValueOnce({ items: [record(1)], nextCursor: null });
    remove.mockRejectedValueOnce(new Error("locked"));
    const { history, stop } = setup();
    await flush();
    await history.remove(1);
    expect(history.items.value).toHaveLength(1);
    expect(history.error.value).toContain("locked");
    stop();
  });
});
