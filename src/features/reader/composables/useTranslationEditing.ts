// 阅读页的译文编辑：草稿绑定在「章 + 句」上，提交时写回它自己的那一句，
// 与此后焦点、章节、窗口如何变化无关。写入在这里串行排队，离开页面前可以等它们落盘。
import { ref } from "vue";
import { applyTranslations, type TranslationWrite } from "../../../api/books";

export interface DraftTarget {
  chapterFile: string;
  blockId: string;
  sentenceId: string;
}

export interface TranslationDraft extends DraftTarget {
  /** Identifies this draft, so a late blur from an old editor cannot commit a newer one. */
  key: number;
  original: string;
  text: string;
}

interface QueuedWrite extends DraftTarget {
  seq: number;
  text: string;
}

type ApplyApi = (
  bookId: string,
  chapterFile: string,
  items: TranslationWrite[],
) => Promise<string[]>;

export interface TranslationEditingOptions {
  bookId: () => string;
  /** Mirror a committed text into the chapter on screen, if that chapter is still loaded. */
  applyLocal: (target: DraftTarget, text: string) => void;
  onError?: (message: string) => void;
  api?: ApplyApi;
}

export function useTranslationEditing(options: TranslationEditingOptions) {
  const api = options.api ?? applyTranslations;
  const draft = ref<TranslationDraft | null>(null);
  let nextKey = 1;
  let nextSeq = 1;
  /** Newest write per sentence; an older failure is never retried over a newer write. */
  const latest = new Map<string, number>();
  const failed = new Map<string, QueuedWrite>();
  let chain: Promise<void> = Promise.resolve();
  /** During a hand-off (leaving the page or chapter) no new draft may open. */
  const locked = ref(false);

  const keyOf = (target: DraftTarget) => `${target.chapterFile}\u0000${target.sentenceId}`;

  function start(target: DraftTarget, current: string) {
    if (locked.value) return;
    commit();
    draft.value = { ...target, key: nextKey++, original: current, text: current };
  }

  function input(text: string) {
    if (draft.value) draft.value.text = text;
  }

  /** Commits the open draft (only the one with `key`, when given). True if one was committed. */
  function commit(key?: number): boolean {
    const current = draft.value;
    if (!current || (key !== undefined && key !== current.key)) return false;
    draft.value = null;
    if (current.text !== current.original) save(current, current.text);
    return true;
  }

  function cancel(key?: number) {
    if (draft.value && (key === undefined || key === draft.value.key)) draft.value = null;
  }

  function save(target: DraftTarget, text: string) {
    options.applyLocal(target, text);
    const write: QueuedWrite = {
      chapterFile: target.chapterFile,
      blockId: target.blockId,
      sentenceId: target.sentenceId,
      text,
      seq: nextSeq++,
    };
    latest.set(keyOf(write), write.seq);
    enqueue(write);
  }

  function enqueue(write: QueuedWrite) {
    chain = chain.then(() => send(write));
  }

  async function send(write: QueuedWrite) {
    const key = keyOf(write);
    try {
      await api(options.bookId(), write.chapterFile, [
        { sentenceId: write.sentenceId, text: write.text, translator: "human" },
      ]);
      const prior = failed.get(key);
      if (prior && prior.seq <= write.seq) failed.delete(key);
    } catch (cause) {
      if (latest.get(key) === write.seq) failed.set(key, write);
      options.onError?.(`保存译文失败：${String(cause)}`);
    }
  }

  /**
   * Hand-off before the chapter or page goes away: blocks new drafts, commits the open one,
   * retries failed writes once and waits until the queue is empty — including writes that
   * join it meanwhile. True when everything is saved. Call `release()` afterwards.
   */
  async function settle(): Promise<boolean> {
    locked.value = true;
    commit();
    for (const write of [...failed.values()]) {
      failed.delete(keyOf(write));
      if (latest.get(keyOf(write)) === write.seq) enqueue(write);
    }
    let current: Promise<void>;
    do {
      current = chain;
      await current;
    } while (current !== chain);
    return failed.size === 0;
  }

  function release() {
    locked.value = false;
  }

  /** The reader chose to go on without the writes that keep failing. */
  function discardFailed() {
    failed.clear();
  }

  return { draft, start, input, commit, cancel, settle, release, discardFailed };
}
