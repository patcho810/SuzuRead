import { describe, expect, it } from "vitest";
import type { Block, Token } from "../../../types/srpkg";
import type { BookReadings, BookTerm, ReadingCorrection } from "../../../api/readings";
import { applyReadingOverrides } from "./readingOverrides";

function blocks(pieces: string[], id = "s1"): Block[] {
  let offset = 0;
  const tokens: Token[] = pieces.map((surface) => {
    const s = offset;
    offset += surface.length;
    return { s, e: offset, surface, phonetic: "もと", lemma: surface, pos: "名詞" };
  });
  return [
    {
      id: "b1",
      type: "paragraph",
      image: null,
      translation: null,
      notes: [],
      gap_before: 0,
      sentences: [
        { id, text: pieces.join(""), tokens, translation: null, indent: false, line_start: true },
      ],
    },
  ];
}
const term = (text = "今日", reading: string | null = "きょう", id = 1): BookTerm => ({
  id,
  term: text,
  reading,
  gloss: "",
  note: null,
});
const correction = (patch: Partial<ReadingCorrection> = {}): ReadingCorrection => ({
  id: 1,
  chapterId: "c1",
  sentenceId: "s1",
  s: 0,
  e: 2,
  surface: "今日",
  reading: "こんにち",
  ...patch,
});
function apply(original: Block[], data: Partial<BookReadings>) {
  return applyReadingOverrides(original, "c1", { terms: [], corrections: [], ...data })[0]
    .sentences[0].tokens;
}

describe("book reading overlays", () => {
  it("changes only the selected occurrence and lets it override the book reading", () => {
    const original = blocks(["今日", "も", "今日"]);
    const result = apply(original, { terms: [term()], corrections: [correction()] });
    expect(result.map((token) => token.phonetic)).toEqual(["こんにち", "もと", "きょう"]);
    expect(original[0].sentences[0].tokens[0].phonetic).toBe("もと");
  });
  it("keeps corrections within their chapter and sentence", () => {
    const original = blocks(["今日"]);
    expect(apply(original, { corrections: [correction({ chapterId: "c2" })] })[0].phonetic).toBe(
      "もと",
    );
    expect(apply(original, { corrections: [correction({ sentenceId: "s2" })] })[0].phonetic).toBe(
      "もと",
    );
  });
  it("matches the longest complete name across tokenizer boundaries", () => {
    const result = apply(blocks(["小鳥", "遊", "は"]), {
      terms: [term("小鳥", "ことり"), term("小鳥遊", "たかなし", 2)],
    });
    expect(result).toHaveLength(2);
    expect(result[0]).toMatchObject({ s: 0, e: 3, surface: "小鳥遊", phonetic: "たかなし" });
  });
  it("does not apply short terms inside a larger word", () => {
    expect(apply(blocks(["人気"]), { terms: [term("人", "ひと")] })[0].phonetic).toBe("もと");
  });
  it("restores the base tokenization and author reading when rules are removed", () => {
    const original = blocks(["小鳥", "遊"]);
    apply(original, { terms: [term("小鳥遊", "たかなし")] });
    expect(apply(original, {})).toEqual(original[0].sentences[0].tokens);
  });
  it("applies occurrence readings after runtime tokens arrive or change", () => {
    const original = blocks(["今日"]);
    original[0].sentences[0].tokens = [];
    expect(apply(original, { corrections: [correction()] })[0].phonetic).toBe("こんにち");
    original[0].sentences[0].tokens = blocks(["今", "日"])[0].sentences[0].tokens;
    expect(apply(original, { corrections: [correction()] })).toHaveLength(1);
  });
  it("rejects stale locations whose surface no longer matches", () => {
    expect(apply(blocks(["明日"]), { corrections: [correction()] })[0].phonetic).toBe("もと");
  });
  it("uses UTF-16 spans for supplementary kanji", () => {
    const result = apply(blocks(["𠮷", "野"]), {
      corrections: [correction({ surface: "𠮷野", e: 3, reading: "よしの" })],
    });
    expect(result[0]).toMatchObject({ surface: "𠮷野", s: 0, e: 3, phonetic: "よしの" });
  });
  it("does not change tokenization for glossary entries with no reading", () => {
    const original = blocks(["小鳥", "遊"]);
    expect(apply(original, { terms: [{ ...term("小鳥遊", null), gloss: "小鸟游" }] })).toEqual(
      original[0].sentences[0].tokens,
    );
  });
});
