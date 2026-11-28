// AI 译文基稿：挑出待译句、按请求预算分批、构造请求、解析模型的「[编号] 译文」回答。
import type { DraftTaskRequest } from "../../../api/ai";
import type { Chapter } from "../../../types/srpkg";

export type DraftScope = "all" | "from-here";

/** "From here" covers at most this many untranslated sentences. */
export const FROM_HERE_LIMIT = 200;
/** Per-request budget; well inside what the backend accepts (80 sentences, 4000 characters). */
const BATCH_SENTENCES = 40;
const BATCH_CHARS = 1500;
/** A single sentence longer than this does not fit a request and is left to the translator. */
const MAX_SENTENCE_CHARS = 3500;
/** Preceding sentences sent along so the model keeps tone and names consistent. */
const CONTEXT_SENTENCES = 6;

export interface DraftPlan {
  /** Sentence ids per request, in reading order. */
  batches: string[][];
  sentences: number;
  chars: number;
}

export function planDraft(
  chapter: Chapter,
  scope: DraftScope,
  fromSentenceId: string | null,
): DraftPlan {
  const all = chapter.blocks.flatMap((block) => block.sentences);
  const start =
    scope === "from-here"
      ? Math.max(
          0,
          all.findIndex((sentence) => sentence.id === fromSentenceId),
        )
      : 0;
  let targets = all.slice(start).filter((sentence) => {
    const length = sentence.text.trim().length;
    return length > 0 && length <= MAX_SENTENCE_CHARS && !sentence.translation?.text.trim();
  });
  if (scope === "from-here") targets = targets.slice(0, FROM_HERE_LIMIT);

  const batches: string[][] = [];
  let batchChars = 0;
  let chars = 0;
  for (const sentence of targets) {
    const length = sentence.text.length;
    const current = batches[batches.length - 1];
    if (!current || current.length >= BATCH_SENTENCES || batchChars + length > BATCH_CHARS) {
      batches.push([sentence.id]);
      batchChars = length;
    } else {
      current.push(sentence.id);
      batchChars += length;
    }
    chars += length;
  }
  return { batches, sentences: targets.length, chars };
}

/** Build the request for one batch from the chapter as it is now (earlier batches already applied). */
export function draftRequest(
  chapter: Chapter,
  batch: string[],
  options: Pick<
    DraftTaskRequest,
    "requestId" | "sourceLang" | "targetLang" | "title" | "brief" | "glossary"
  >,
): DraftTaskRequest {
  const all = chapter.blocks.flatMap((block) => block.sentences);
  const byId = new Map(all.map((sentence) => [sentence.id, sentence]));
  const first = all.findIndex((sentence) => sentence.id === batch[0]);
  return {
    kind: "draft",
    ...options,
    context: all
      .slice(Math.max(0, first - CONTEXT_SENTENCES), Math.max(0, first))
      .filter((sentence) => sentence.text.trim())
      .map((sentence) => ({
        source: sentence.text,
        translation: sentence.translation?.text ?? null,
      })),
    sentences: batch.map((id) => byId.get(id)!.text),
  };
}

/**
 * Parse an answer made of "[n] text" lines. Models occasionally wrap a long line or use
 * full-width brackets: a line without a number continues the previous entry.
 */
export function parseNumbered(answer: string): Map<number, string> {
  const result = new Map<number, string>();
  let current: number | null = null;
  for (const line of answer.split(/\r?\n/)) {
    const match = line.match(/^\s*[[［【](\d+)[\]］】]\s*(.*)$/);
    if (match) {
      current = Number(match[1]);
      result.set(current, match[2].trim());
    } else if (current !== null && line.trim()) {
      result.set(current, `${result.get(current)}\n${line.trim()}`);
    }
  }
  return result;
}

/** Match the answer back to the batch; sentences the model skipped stay untranslated. */
export function draftResults(batch: string[], answer: string) {
  const lines = parseNumbered(answer);
  const items = batch.flatMap((sentenceId, index) => {
    const text = lines.get(index + 1);
    return text ? [{ sentenceId, text }] : [];
  });
  return { items, missing: batch.length - items.length };
}
