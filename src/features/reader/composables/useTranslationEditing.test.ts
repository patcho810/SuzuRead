import { describe, expect, it, vi } from "vitest";
import type { TranslationWrite } from "../../../api/books";
import { useTranslationEditing, type DraftTarget } from "./useTranslationEditing";

const target = (sentenceId: string, chapterFile = "content/ch1.json"): DraftTarget => ({
  chapterFile,
  blockId: "b1",
  sentenceId,
});

interface Call {
  chapterFile: string;
  items: TranslationWrite[];
}

/** A fake backend whose writes finish only when released, in any order the test wants. */
function deferredApi() {
  const calls: Call[] = [];
  const pending: Array<{ resolve: () => void; reject: (e: unknown) => void }> = [];
  const api = vi.fn((_bookId: string, chapterFile: string, items: TranslationWrite[]) => {
    calls.push({ chapterFile, items });
    return new Promise<string[]>((resolve, reject) => {
      pending.push({
        resolve: () => resolve(items.map((item) => item.sentenceId)),
        reject,
      });
    });
  });
  return { api, calls, pending };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup(api: ReturnType<typeof deferredApi>["api"]) {
  const local: Array<[string, string]> = [];
  const errors: string[] = [];
  const editing = useTranslationEditing({
    bookId: () => "book",
    applyLocal: (t, text) => local.push([t.sentenceId, text]),
    onError: (message) => errors.push(message),
    api,
  });
  return { editing, local, errors };
}

describe("useTranslationEditing", () => {
  it("commits only changed drafts, as human writes to the draft's own sentence", async () => {
    const backend = deferredApi();
    const { editing, local } = setup(backend.api);

    editing.start(target("s1"), "原译");
    expect(editing.commit()).toBe(true);
    expect(backend.calls).toHaveLength(0);

    editing.start(target("s1"), "原译");
    editing.input("新译");
    editing.commit();
    await tick();
    expect(local).toEqual([["s1", "新译"]]);
    expect(backend.calls).toEqual([
      {
        chapterFile: "content/ch1.json",
        items: [{ sentenceId: "s1", text: "新译", translator: "human" }],
      },
    ]);
    backend.pending[0].resolve();
    expect(await editing.settle()).toBe(true);
  });

  it("ignores a late commit or cancel from an older editor", () => {
    const backend = deferredApi();
    const { editing } = setup(backend.api);
    editing.start(target("s1"), "");
    const first = editing.draft.value!.key;
    editing.input("一");
    // Enter commits and a new draft opens on the next sentence…
    editing.commit(first);
    editing.start(target("s2"), "");
    // …then the old textarea's blur arrives: it must not end the new draft.
    expect(editing.commit(first)).toBe(false);
    editing.cancel(first);
    expect(editing.draft.value?.sentenceId).toBe("s2");
    // Enter followed by blur on the same draft commits once.
    const second = editing.draft.value!.key;
    editing.input("二");
    expect(editing.commit(second)).toBe(true);
    expect(editing.commit(second)).toBe(false);
    expect(backend.calls.length).toBeLessThanOrEqual(1);
  });

  it("starting another draft commits the open one; cancel discards it", async () => {
    const backend = deferredApi();
    const { editing } = setup(backend.api);
    editing.start(target("s1"), "");
    editing.input("一");
    editing.start(target("s2"), "旧");
    editing.input("不要了");
    editing.cancel();
    expect(editing.draft.value).toBeNull();
    await tick();
    expect(backend.calls.map((call) => call.items[0].sentenceId)).toEqual(["s1"]);
  });

  it("sends writes one at a time and idle() waits for the last one", async () => {
    const backend = deferredApi();
    const { editing } = setup(backend.api);
    for (const [id, text] of [
      ["s1", "一"],
      ["s2", "二"],
    ]) {
      editing.start(target(id), "");
      editing.input(text);
      editing.commit();
    }
    let idle = false;
    void editing.settle().then(() => (idle = true));
    await tick();
    expect(backend.calls).toHaveLength(1);
    backend.pending[0].resolve();
    await tick();
    expect(backend.calls).toHaveLength(2);
    expect(idle).toBe(false);
    backend.pending[1].resolve();
    await tick();
    expect(idle).toBe(true);
  });

  it("flush retries failures once and reports what could not be saved", async () => {
    const backend = deferredApi();
    const { editing, errors } = setup(backend.api);
    editing.start(target("s1"), "");
    editing.input("一");
    editing.commit();
    await tick();
    backend.pending[0].reject("disk full");
    await tick();
    expect(errors).toHaveLength(1);

    // Leaving retries; it fails again, so the page asks the reader.
    const firstTry = editing.settle();
    await tick();
    expect(backend.calls).toHaveLength(2);
    backend.pending[1].reject("disk full");
    expect(await firstTry).toBe(false);

    editing.release();
    // The next attempt succeeds.
    const secondTry = editing.settle();
    await tick();
    backend.pending[2].resolve();
    expect(await secondTry).toBe(true);
    expect(backend.calls.map((call) => call.items[0].text)).toEqual(["一", "一", "一"]);
    editing.release();

    // discardFailed lets the reader leave without the failing write.
    editing.start(target("s3"), "");
    editing.input("三");
    editing.commit();
    await tick();
    backend.pending[3].reject("disk full");
    await tick();
    editing.discardFailed();
    expect(await editing.settle()).toBe(true);
  });

  it("never retries an older failed write over a newer one", async () => {
    const backend = deferredApi();
    const { editing } = setup(backend.api);
    editing.start(target("s1"), "");
    editing.input("旧");
    editing.commit();
    editing.start(target("s1"), "旧");
    editing.input("新");
    editing.commit();
    await tick();
    backend.pending[0].reject("busy");
    await tick();
    backend.pending[1].resolve();
    expect(await editing.settle()).toBe(true);
    expect(backend.calls.map((call) => call.items[0].text)).toEqual(["旧", "新"]);
  });

  it("a hand-off commits the open draft, pauses editing and waits for every write", async () => {
    const backend = deferredApi();
    const { editing } = setup(backend.api);
    editing.start(target("s1"), "");
    editing.input("一");
    editing.commit();
    // A draft is still open when the reader leaves: it is committed too.
    editing.start(target("s2"), "");
    editing.input("二");
    let done: boolean | null = null;
    void editing.settle().then((saved) => (done = saved));
    expect(editing.draft.value).toBeNull();
    // While waiting, no new draft can open (so nothing new can be lost or slip past).
    editing.start(target("s3"), "");
    expect(editing.draft.value).toBeNull();
    await tick();
    backend.pending[0].resolve();
    await tick();
    expect(done).toBeNull();
    expect(backend.calls).toHaveLength(2);
    // A write joining the queue mid-wait is waited for as well.
    editing.release();
    editing.start(target("s3"), "");
    editing.input("三");
    editing.commit();
    backend.pending[1].resolve();
    await tick();
    expect(done).toBeNull();
    backend.pending[2].resolve();
    await tick();
    expect(done).toBe(true);
    expect(backend.calls.map((call) => call.items[0].text)).toEqual(["一", "二", "三"]);
  });
});
