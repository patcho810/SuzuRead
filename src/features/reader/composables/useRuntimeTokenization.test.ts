import { ref } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { tokenizeTexts } from "../../../api/dictionary";
import type { Chapter, Manifest } from "../../../types/srpkg";
import { useRuntimeTokenization } from "./useRuntimeTokenization";

vi.mock("../../../api/dictionary", () => ({ tokenizeTexts: vi.fn() }));

const manifest = (): Manifest => ({
  spec_version: "2.1",
  manifest_package_id: "book",
  title: "Book",
  authors: [],
  description: null,
  cover: null,
  source_lang: "ja",
  target_lang: "zh-CN",
  features: { phonetic: false, fine_translation: false, tokenized: false, audio: false },
  chapters: [],
  extensions: null,
});

const chapter = (): Chapter => ({
  chapter_id: "c1",
  blocks: [
    {
      id: "b1",
      type: "paragraph",
      image: null,
      translation: null,
      notes: [],
      gap_before: 0,
      sentences: [
        {
          id: "s1",
          text: "猫です。",
          tokens: [],
          translation: null,
          indent: false,
          line_start: true,
        },
      ],
    },
  ],
});

describe("runtime chapter tokenization", () => {
  beforeEach(() => vi.mocked(tokenizeTexts).mockReset());

  it("fills empty tokens in memory", async () => {
    vi.mocked(tokenizeTexts).mockResolvedValue({
      status: "ok",
      tokens: [[{ s: 0, e: 1, surface: "猫", phonetic: "ねこ", lemma: "猫", pos: "名詞" }]],
    });
    const currentChapter = ref<Chapter | null>(chapter());
    const runtime = useRuntimeTokenization(ref<Manifest | null>(manifest()), currentChapter);
    await runtime.prepare();
    expect(runtime.status.value).toBe("ready");
    expect(currentChapter.value?.blocks[0].sentences[0].tokens[0].surface).toBe("猫");
  });

  it("surfaces a missing tokenizer without mutating the chapter", async () => {
    vi.mocked(tokenizeTexts).mockResolvedValue({ status: "missing_dictionary", language: "ja" });
    const currentChapter = ref<Chapter | null>(chapter());
    const runtime = useRuntimeTokenization(ref<Manifest | null>(manifest()), currentChapter);
    await runtime.prepare();
    expect(runtime.status.value).toBe("missing_dictionary");
    expect(currentChapter.value?.blocks[0].sentences[0].tokens).toEqual([]);
  });
});
