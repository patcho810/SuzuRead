import type { BookReadings, BookTerm, ReadingCorrection } from "../../../api/readings";
import type { Block, Sentence, Token } from "../../../types/srpkg";

interface Span {
  s: number;
  e: number;
  surface: string;
  reading: string;
}
const overlaps = (a: Span | Token, b: Span | Token) => a.s < b.e && b.s < a.e;

/** 在副本上覆盖读音，原始 tokens 保留以便删除规则后精确恢复。 */
export function applyReadingOverrides(
  blocks: Block[],
  chapterId: string,
  data: BookReadings,
): Block[] {
  const terms = new Map<string, BookTerm[]>();
  for (const term of data.terms) {
    if (!term.reading || !term.term) continue;
    const key = term.term[0];
    const entries = terms.get(key) ?? [];
    entries.push(term);
    terms.set(key, entries);
  }
  for (const entries of terms.values()) entries.sort((a, b) => b.term.length - a.term.length);
  const corrections = new Map<string, ReadingCorrection[]>();
  for (const correction of data.corrections) {
    if (correction.chapterId !== chapterId) continue;
    const entries = corrections.get(correction.sentenceId) ?? [];
    entries.push(correction);
    corrections.set(correction.sentenceId, entries);
  }
  return blocks.map((block) => ({
    ...block,
    sentences: block.sentences.map((sentence) =>
      applyToSentence(sentence, terms, corrections.get(sentence.id) ?? []),
    ),
  }));
}

function applyToSentence(
  sentence: Sentence,
  terms: Map<string, BookTerm[]>,
  corrections: ReadingCorrection[],
): Sentence {
  const spans: Span[] = [];
  // 当前位置修正优先；若历史修正互相重叠，以最近一次保存的记录为准。
  for (const entry of [...corrections].sort((a, b) => b.id - a.id)) {
    if (
      entry.s < 0 ||
      entry.e <= entry.s ||
      sentence.text.slice(entry.s, entry.e) !== entry.surface
    )
      continue;
    if (!spans.some((span) => overlaps(span, entry))) spans.push(entry);
  }
  const ends = new Set(sentence.tokens.map((token) => token.e));
  // 词表只匹配完整 token 或连续 token，防止「人」误覆盖「人気」的一部分。
  // 长词优先，使拆开的姓名也能整体注音。
  for (const token of sentence.tokens) {
    for (const term of terms.get(sentence.text[token.s]) ?? []) {
      const end = token.s + term.term.length;
      if (!ends.has(end) || !sentence.text.startsWith(term.term, token.s)) continue;
      const span = { s: token.s, e: end, surface: term.term, reading: term.reading! };
      if (spans.some((existing) => overlaps(existing, span))) continue;
      spans.push(span);
      break;
    }
  }
  if (!spans.length) return sentence;
  const tokens = sentence.tokens.filter((token) => !spans.some((span) => overlaps(span, token)));
  for (const span of spans) {
    const original = sentence.tokens.find((token) => token.s === span.s && token.e === span.e);
    tokens.push({
      s: span.s,
      e: span.e,
      surface: span.surface,
      phonetic: span.reading,
      lemma: original?.lemma ?? span.surface,
      pos: original?.pos ?? null,
    });
  }
  tokens.sort((a, b) => a.s - b.s);
  return { ...sentence, tokens };
}
