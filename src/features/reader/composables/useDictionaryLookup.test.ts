import { describe, expect, it, vi } from "vitest";
import { lookupWord } from "../../../api/dictionary";
import type { Sentence, Token } from "../../../types/srpkg";
import { useDictionaryLookup } from "./useDictionaryLookup";
import type { HistorySource } from "../../../api/history";

vi.mock("../../../api/dictionary", () => ({ lookupWord: vi.fn() }));

const token: Token = {
  s: 0,
  e: 3,
  surface: "食べた",
  phonetic: "たべた",
  lemma: "食べる",
  pos: "動詞",
};
const sentence: Sentence = {
  id: "s1",
  text: "食べた。",
  tokens: [token],
  translation: null,
  indent: false,
  line_start: true,
};

const source: HistorySource = {
  libraryId: "book",
  projectId: null,
  sourceTitle: "书名",
  chapterId: "c1",
  chapterFile: "content/c1.json",
  chapterTitle: "第一章",
  blockId: "b1",
  sentenceId: "s1",
};

describe("dictionary history persistence", () => {
  it("archives successful results with the original location", async () => {
    let current = { ...source };
    const write = vi.fn().mockResolvedValue(undefined);
    const onError = vi.fn();
    vi.mocked(lookupWord).mockImplementationOnce(async () => {
      current = { ...source, chapterId: "c2" };
      return {
        status: "ok",
        entries: [
          {
            sequence: 1,
            headwords: ["食べる"],
            readings: ["たべる"],
            common: true,
            matchKind: "lemma",
            senses: [{ pos: ["v1"], glosses: [{ language: "eng", text: "to eat" }] }],
          },
        ],
      };
    });
    const lookup = useDictionaryLookup({ source: () => current, write, onError });
    await lookup.lookupToken("ja", "zh-CN", token, sentence);
    await Promise.resolve();
    expect(write).toHaveBeenCalledWith(
      expect.objectContaining({
        origin: "dictionary",
        text: "食べた",
        source,
        translation: expect.stringContaining("to eat"),
      }),
    );
  });

  it("does not archive a missing dictionary as a successful query", async () => {
    const write = vi.fn();
    vi.mocked(lookupWord).mockResolvedValueOnce({
      status: "missing_dictionary",
      language: "ja",
      kind: "lexicon",
    });
    const lookup = useDictionaryLookup({ source: () => source, write, onError: vi.fn() });
    await lookup.lookupToken("ja", "zh-CN", token, sentence);
    expect(write).not.toHaveBeenCalled();
  });
});

describe("dictionary lookup", () => {
  it("passes morphology to the backend and records the result", async () => {
    vi.mocked(lookupWord).mockResolvedValue({
      status: "ok",
      entries: [
        {
          sequence: 1,
          headwords: ["食べる"],
          readings: ["たべる"],
          common: true,
          matchKind: "lemma",
          senses: [{ pos: ["v1"], glosses: [{ language: "eng", text: "to eat" }] }],
        },
      ],
    });
    const lookup = useDictionaryLookup();
    await lookup.lookupToken("ja", "zh-CN", token, sentence);
    expect(lookupWord).toHaveBeenCalledWith(
      expect.objectContaining({ surface: "食べた", lemma: "食べる", phonetic: "たべた" }),
    );
    expect(lookup.state.status).toBe("ready");
    expect(lookup.history.value[0].summary).toBe("to eat");
  });

  it("keeps a useful history item when JMdict is missing", async () => {
    vi.mocked(lookupWord).mockResolvedValue({
      status: "missing_dictionary",
      language: "ja",
      kind: "lexicon",
    });
    const lookup = useDictionaryLookup();
    await lookup.lookupToken("ja", "en", token, sentence);
    expect(lookup.state.status).toBe("missing_dictionary");
    expect(lookup.history.value[0].summary).toBe("需要安装释义词典");
  });
});
