import { ref } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { tokenizeTexts } from "../../../api/dictionary";
import type { Chapter, Manifest } from "../../../types/srpkg";
import { useRuntimeTokenization } from "./useRuntimeTokenization";

vi.mock("../../../api/dictionary", () => ({
  tokenizeTexts: vi.fn(),
  onDictionaryInstallProgress: vi.fn().mockResolvedValue(() => {}),
}));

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

  it("sentence mode skips analysis and preserves stored tokens for switching back", async () => {
    const current = chapter();
    current.blocks[0].sentences[0].tokens = [
      { s: 0, e: 1, surface: "猫", phonetic: "ねこ", lemma: null, pos: null },
    ];
    const mode = ref<"auto" | "sentence">("sentence");
    const runtime = useRuntimeTokenization(ref(manifest()), ref(current), mode);
    await runtime.prepare();
    expect(tokenizeTexts).not.toHaveBeenCalled();
    expect(current.blocks[0].sentences[0].tokens).toHaveLength(1);
    mode.value = "auto";
    await runtime.prepare();
    expect(runtime.status.value).toBe("ready");
    expect(current.blocks[0].sentences[0].tokens[0].phonetic).toBe("ねこ");
  });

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
