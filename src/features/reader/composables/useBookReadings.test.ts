import { afterEach, describe, expect, it, vi } from "vitest";
import { effectScope, ref } from "vue";
import type { BookReadings, BookTermInput } from "../../../api/readings";
import { useBookReadings, type BookReadingsApi } from "./useBookReadings";

const empty: BookReadings = { terms: [], corrections: [] };
const populated: BookReadings = {
  terms: [{ id: 1, term: "今日", reading: "きょう", gloss: "今天", note: null }],
  corrections: [],
};
const input: BookTermInput = { ...populated.terms[0], id: null };
const scopes: ReturnType<typeof effectScope>[] = [];
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}
function setup(get = vi.fn<BookReadingsApi["get"]>().mockResolvedValue(empty)) {
  const libraryId = ref("book1");
  const onError = vi.fn();
  const api = {
    get,
    saveTerm: vi.fn<BookReadingsApi["saveTerm"]>().mockResolvedValue(populated),
    deleteTerm: vi.fn<BookReadingsApi["deleteTerm"]>().mockResolvedValue(empty),
    saveCorrection: vi.fn<BookReadingsApi["saveCorrection"]>().mockResolvedValue(empty),
    deleteCorrection: vi.fn<BookReadingsApi["deleteCorrection"]>().mockResolvedValue(empty),
  };
  const scope = effectScope();
  scopes.push(scope);
  const state = scope.run(() => useBookReadings(libraryId, onError, api))!;
  return { api, state, libraryId, onError };
}
async function flush() {
  for (let i = 0; i < 5; i += 1) await Promise.resolve();
}
afterEach(() => {
  scopes.splice(0).forEach((scope) => scope.stop());
});

describe("book reading persistence", () => {
  it("applies only saved results and reports failed mutations without losing prior data", async () => {
    const { state, api, onError } = setup();
    await flush();
    expect(await state.saveTerm(input)).toBe(true);
    expect(api.saveTerm).toHaveBeenCalledWith("book1", input);
    api.deleteTerm.mockRejectedValueOnce(new Error("disk full"));
    expect(await state.deleteTerm(1)).toBe(false);
    expect(state.data.value.terms).toHaveLength(1);
    expect(onError).toHaveBeenCalledWith(expect.stringContaining("disk full"));
  });
  it("ignores an old book response after changing books", async () => {
    const request = deferred<BookReadings>();
    const { state, libraryId } = setup(
      vi.fn<BookReadingsApi["get"]>().mockReturnValueOnce(request.promise).mockResolvedValue(empty),
    );
    libraryId.value = "book2";
    await flush();
    request.resolve(populated);
    await flush();
    expect(state.data.value).toEqual(empty);
    expect(state.ready.value).toBe(true);
  });
  it("does not apply a save from the previous book to the newly opened book", async () => {
    const { state, api, libraryId } = setup();
    await flush();
    const request = deferred<BookReadings>();
    api.saveTerm.mockReturnValueOnce(request.promise);
    const saving = state.saveTerm(input);
    libraryId.value = "book2";
    await flush();
    request.resolve(populated);
    expect(await saving).toBe(false);
    expect(state.data.value).toEqual(empty);
  });
  it("blocks duplicate saves until the first write is settled", async () => {
    const { state, api } = setup();
    await flush();
    const request = deferred<BookReadings>();
    api.saveTerm.mockReturnValueOnce(request.promise);
    const first = state.saveTerm(input);
    expect(await state.saveTerm(input)).toBe(false);
    expect(api.saveTerm).toHaveBeenCalledTimes(1);
    request.resolve(populated);
    expect(await first).toBe(true);
  });
  it("allows reloading after a read failure", async () => {
    const { state } = setup(
      vi
        .fn<BookReadingsApi["get"]>()
        .mockRejectedValueOnce(new Error("locked"))
        .mockResolvedValue(populated),
    );
    await flush();
    expect(state.ready.value).toBe(false);
    expect(state.error.value).toContain("locked");
    await state.reload();
    expect(state.ready.value).toBe(true);
    expect(state.error.value).toBeNull();
  });
});
