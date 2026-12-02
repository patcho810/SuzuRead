// 阅读页的译文编辑：草稿绑定在「章 + 句」上，提交时写回它自己的那一句，
// 与此后焦点、章节、窗口如何变化无关。写入在这里串行排队，离开页面前可以等它们落盘。
// 接受 AI 建议也排在同一个队列里，保证它落在读者之前的修改之后。
import { ref } from "vue";
import { applyTranslations, type TranslationWrite } from "../../../api/books";
import type { Translation } from "../../../types/srpkg";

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
  applyLocal: (target: DraftTarget, text: string, translator: Translation["translator"]) => void;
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
  /** Hand-offs in progress (leaving the page or chapter): while any holds, no new draft opens. */
  const holds = ref(0);

  const keyOf = (target: DraftTarget) => `${target.chapterFile}\u0000${target.sentenceId}`;

  function start(target: DraftTarget, current: string) {
    if (holds.value > 0) return;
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
    options.applyLocal(target, text, "human");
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
   * Writes an accepted AI suggestion after every write already queued, and only while the
   * sentence still holds `expected` (the translation the reader compared it with).
   * `changed`: the translation moved on meanwhile and nothing was written.
   * `superseded`: the reader edited the sentence again before it was written; their newer
   * write, queued behind this one, decides what the sentence holds.
   */
  function accept(
    target: DraftTarget,
    text: string,
    expected: string,
  ): Promise<"written" | "changed" | "failed" | "superseded"> {
    const key = keyOf(target);
    const seq = nextSeq++;
    const newer = () => (latest.get(key) ?? 0) > seq;
    const result = chain.then(async () => {
      try {
        const written = await api(options.bookId(), target.chapterFile, [
          { sentenceId: target.sentenceId, text, translator: "ai", expected },
        ]);
        if (newer()) return "superseded" as const;
        if (!written.includes(target.sentenceId)) return "changed" as const;
        // It landed on top of every earlier write, so none of those needs a retry any more.
        latest.set(key, seq);
        failed.delete(key);
        options.applyLocal(target, text, "ai");
        return "written" as const;
      } catch (cause) {
        options.onError?.(`保存译文失败：${String(cause)}`);
        return newer() ? ("superseded" as const) : ("failed" as const);
      }
    });
    chain = result.then(() => undefined);
    return result;
  }

  /**
   * Blocks new drafts until the returned function is called. Each hand-off holds its own pause,
   * so finishing one (a chapter switch) never resumes editing under another (leaving the page).
   */
  function pause(): () => void {
    holds.value++;
    let held = true;
    return () => {
      if (!held) return;
      held = false;
      holds.value--;
    };
  }

  /**
   * Hand-off before the chapter or page goes away (call `pause()` first): commits the open
   * draft, retries failed writes once and waits until the queue is empty — including writes
   * that join it meanwhile. True when everything is saved.
   */
  async function settle(): Promise<boolean> {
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

  /** The reader chose to go on without the writes that keep failing. */
  function discardFailed() {
    failed.clear();
  }

  /** Changes whenever a write to the sentence is queued or lands; tells a stale read from a fresh one. */
  function revision(target: DraftTarget): number {
    return latest.get(keyOf(target)) ?? 0;
  }

  return { draft, start, input, commit, cancel, accept, revision, pause, settle, discardFailed };
}
