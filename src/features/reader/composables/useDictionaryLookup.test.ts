import { describe, expect, it, vi } from "vitest";
import { lookupWord } from "../../../api/dictionary";
import type { Sentence, Token } from "../../../types/srpkg";
import { useDictionaryLookup } from "./useDictionaryLookup";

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
