// chapterEdits 单测：覆盖 §3/§4/§7 定死的规则——id 唯一 / staleness 置位清除 /
// split-merge 边界 / offset 合法性 / 方案 A（文本块恒含句）/ deletedIds 防复用。
import { describe, it, expect } from "vitest";
import type { Block, Chapter, Sentence, Translation } from "../../../types/srpkg";
import { emptyEditorState, type EditorState } from "../../../types/editor";
import {
  allocId,
  deleteBlock,
  deleteSentence,
  editSentenceText,
  injectTranslation,
  confirmTranslation,
  insertBlock,
  insertSentence,
  mergeBlocks,
  mergeSentences,
  setBlockReviewNeeded,
  setBlockType,
  splitBlock,
  splitSentence,
} from "./chapterEdits";

// ---- 造数据小工具 -----------------------------------------------------------

function tr(text: string, translator: Translation["translator"] = "human"): Translation {
  return { text, translator };
}

function sent(id: string, text: string, translation: Translation | null = null): Sentence {
  return {
    id,
    text,
    tokens: [{ s: 0, e: text.length, surface: text, phonetic: null, lemma: null, pos: null }],
    translation,
    indent: false,
    line_start: true,
  };
}

function textBlock(id: string, sentences: Sentence[]): Block {
  return {
    id,
    type: "paragraph",
    sentences,
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
  };
}

function imageBlock(id: string): Block {
  return {
    id,
    type: "image",
    sentences: [],
    image: { src: "assets/a.png", alt: null, caption: null, width: null, height: null },
    translation: null,
    notes: [],
    gap_before: 0,
  };
}

function chapter(blocks: Block[]): Chapter {
  return { chapter_id: "ch001", blocks };
}

describe("translation source and confirmation", () => {
  it("AI stays AI after confirmation and imported source stays imported", () => {
    const ch = chapter([textBlock("b1", [sent("s1", "猫")])]);
    const ai = injectTranslation(ch, emptyEditorState(), "b1", "s1", "猫", "ai");
    expect(ai.editor.sentences.s1.translated).toBe(false);
    expect(ai.editor.sentences.s1.reviewNeeded).toBe(true);
    ai.editor.sentences.s1.translationImported = true;
    const confirmed = confirmTranslation(ai.chapter, ai.editor, "b1", "s1");
    expect(confirmed.chapter.blocks[0].sentences[0].translation?.translator).toBe("ai");
    expect(confirmed.editor.sentences.s1).toMatchObject({
      translated: true,
      reviewNeeded: false,
      translationImported: true,
    });
    const edited = injectTranslation(confirmed.chapter, confirmed.editor, "b1", "s1", "小猫");
    expect(edited.editor.sentences.s1.translationImported).toBe(false);
    expect(edited.chapter.blocks[0].sentences[0].translation?.translator).toBe("human");
  });
});

/** 收集章内所有 sentence/block id，供唯一性断言。 */
function allIds(ch: Chapter): string[] {
  const ids: string[] = [];
  for (const b of ch.blocks) {
    ids.push(b.id);
    for (const s of b.sentences) ids.push(s.id);
  }
  return ids;
}

function expectUnique(ids: string[]): void {
  expect(new Set(ids).size).toBe(ids.length);
}

// ---- allocId ---------------------------------------------------------------

describe("allocId", () => {
  it("取当前章最大序号 +1", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a"), sent("ch001-b001-s003", "b")]),
    ]);
    expect(allocId("ch001-b001-s", ch, emptyEditorState())).toBe("ch001-b001-s004");
  });

  it("避开 deletedIds 中的已删 id", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const editor = { ...emptyEditorState(), deletedIds: ["ch001-b001-s005"] };
    expect(allocId("ch001-b001-s", ch, editor)).toBe("ch001-b001-s006");
  });

  it("无匹配前缀时从 001 起", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    expect(allocId("ch001-b002-s", ch, emptyEditorState())).toBe("ch001-b002-s001");
  });
});

// ---- editSentenceText ------------------------------------------------------

describe("editSentenceText", () => {
  it("清空 tokens 并置 textModified + tokensStale", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "old")])]);
    const r = editSentenceText(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", "new");
    const s = r.chapter.blocks[0].sentences[0];
    expect(s.text).toBe("new");
    expect(s.tokens).toEqual([]);
    expect(r.editor.sentences["ch001-b001-s001"]).toMatchObject({
      textModified: true,
      tokensStale: true,
    });
  });

  it("已有译文时置 translationStale", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "old", tr("旧译"))])]);
    const r = editSentenceText(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", "new");
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("旧译"));
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(true);
  });

  it("无译文时不置 translationStale", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "old")])]);
    const r = editSentenceText(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", "new");
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(false);
  });

  it("不改动入参（纯函数）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "old")])]);
    const editor = emptyEditorState();
    editSentenceText(ch, editor, "ch001-b001", "ch001-b001-s001", "new");
    expect(ch.blocks[0].sentences[0].text).toBe("old");
    expect(editor.sentences).toEqual({});
  });
});

// ---- splitSentence ---------------------------------------------------------

describe("splitSentence", () => {
  it("原句保留 id 取前半，新片段取新 id 取后半", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abcdef")])]);
    const r = splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 3);
    const sents = r.chapter.blocks[0].sentences;
    expect(sents).toHaveLength(2);
    expect(sents[0].id).toBe("ch001-b001-s001");
    expect(sents[0].text).toBe("abc");
    expect(sents[1].text).toBe("def");
    expect(sents[1].id).not.toBe("ch001-b001-s001");
    expectUnique(allIds(r.chapter));
  });

  it("两句 tokens 都清空，前半置 stale", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abcdef")])]);
    const r = splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 3);
    const sents = r.chapter.blocks[0].sentences;
    expect(sents[0].tokens).toEqual([]);
    expect(sents[1].tokens).toEqual([]);
    expect(r.editor.sentences["ch001-b001-s001"].tokensStale).toBe(true);
    expect(r.editor.sentences[sents[1].id].tokensStale).toBe(true);
  });

  it("原译文保留给前半句并置 translationStale，后半句无译文", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abcdef", tr("旧译"))])]);
    const r = splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 3);
    const sents = r.chapter.blocks[0].sentences;
    expect(sents[0].translation).toEqual(tr("旧译"));
    expect(sents[1].translation).toBeNull();
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(true);
  });

  it("后半句续写行（line_start=false）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abcdef")])]);
    const r = splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 3);
    expect(r.chapter.blocks[0].sentences[1].line_start).toBe(false);
  });

  it("offset=0 抛错（禁止空切分）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abc")])]);
    expect(() =>
      splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 0),
    ).toThrow();
  });

  it("offset=text.length 抛错（禁止空切分）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abc")])]);
    expect(() =>
      splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 3),
    ).toThrow();
  });

  it("offset 落在 surrogate pair 中间抛错", () => {
    // "𠮷" 是 astral 字符（U+20BB7），占两个 UTF-16 code unit，offset=1 切进 surrogate pair。
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a𠮷b")])]);
    // text = "a" + 高代理 + 低代理 + "b"，length=4；offset=2 切进 surrogate pair。
    expect(() => splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 2)).toThrow(
      /surrogate/,
    );
  });

  it("offset 落在 surrogate pair 边界（合法）不抛错", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a𠮷b")])]);
    // offset=1 在 "a" 之后、代理对之前，是合法边界。
    const r = splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 1);
    expect(r.chapter.blocks[0].sentences[0].text).toBe("a");
    expect(r.chapter.blocks[0].sentences[1].text).toBe("𠮷b");
  });

  it("非整数 offset 抛错", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "abcdef")])]);
    expect(() =>
      splitSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", 1.5),
    ).toThrow();
  });
});

// ---- mergeSentences --------------------------------------------------------

describe("mergeSentences", () => {
  it("保留首句 id，次句 id 记入 deletedIds，text 拼接", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "abc"), sent("ch001-b001-s002", "def")]),
    ]);
    const r = mergeSentences(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "ch001-b001-s002",
    );
    const sents = r.chapter.blocks[0].sentences;
    expect(sents).toHaveLength(1);
    expect(sents[0].id).toBe("ch001-b001-s001");
    expect(sents[0].text).toBe("abcdef");
    expect(sents[0].tokens).toEqual([]);
    expect(r.editor.deletedIds).toContain("ch001-b001-s002");
  });

  it("两句都有译文 → 拼接 + stale", () => {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "abc", tr("译1")),
        sent("ch001-b001-s002", "def", tr("译2")),
      ]),
    ]);
    const r = mergeSentences(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "ch001-b001-s002",
    );
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("译1译2"));
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(true);
  });

  it("仅首句有译文 → 保留 + stale", () => {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "abc", tr("译1")),
        sent("ch001-b001-s002", "def"),
      ]),
    ]);
    const r = mergeSentences(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "ch001-b001-s002",
    );
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("译1"));
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(true);
  });

  it("仅次句有译文 → 保留 + stale", () => {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "abc"),
        sent("ch001-b001-s002", "def", tr("译2")),
      ]),
    ]);
    const r = mergeSentences(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "ch001-b001-s002",
    );
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("译2"));
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(true);
  });

  it("都无译文 → null，不置 translationStale", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "abc"), sent("ch001-b001-s002", "def")]),
    ]);
    const r = mergeSentences(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "ch001-b001-s002",
    );
    expect(r.chapter.blocks[0].sentences[0].translation).toBeNull();
    expect(r.editor.sentences["ch001-b001-s001"].translationStale).toBe(false);
  });

  it("非相邻句抛错", () => {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "a"),
        sent("ch001-b001-s002", "b"),
        sent("ch001-b001-s003", "c"),
      ]),
    ]);
    expect(() =>
      mergeSentences(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", "ch001-b001-s003"),
    ).toThrow();
  });
});

// ---- insertSentence --------------------------------------------------------

describe("insertSentence", () => {
  it("在指定句后插入空句，新 id 唯一", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = insertSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001");
    const sents = r.chapter.blocks[0].sentences;
    expect(sents).toHaveLength(2);
    expect(sents[1].text).toBe("");
    expect(sents[1].tokens).toEqual([]);
    expect(sents[1].translation).toBeNull();
    expectUnique(allIds(r.chapter));
  });

  it("afterSentenceId=null 插到块首", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = insertSentence(ch, emptyEditorState(), "ch001-b001", null);
    expect(r.chapter.blocks[0].sentences[0].text).toBe("");
    expect(r.chapter.blocks[0].sentences[1].id).toBe("ch001-b001-s001");
  });

  it("图片块拒绝插句", () => {
    const ch = chapter([imageBlock("ch001-b001")]);
    expect(() => insertSentence(ch, emptyEditorState(), "ch001-b001", null)).toThrow();
  });
});

// ---- deleteSentence --------------------------------------------------------

describe("deleteSentence", () => {
  it("删句，id 记入 deletedIds", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a"), sent("ch001-b001-s002", "b")]),
    ]);
    const r = deleteSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s002");
    expect(r.chapter.blocks[0].sentences).toHaveLength(1);
    expect(r.editor.deletedIds).toContain("ch001-b001-s002");
  });

  it("删文本块最后一句 → 连块一起删（方案 A）", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a")]),
      textBlock("ch001-b002", [sent("ch001-b002-s001", "b")]),
    ]);
    const r = deleteSentence(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001");
    expect(r.chapter.blocks).toHaveLength(1);
    expect(r.chapter.blocks[0].id).toBe("ch001-b002");
    expect(r.editor.deletedIds).toEqual(expect.arrayContaining(["ch001-b001-s001", "ch001-b001"]));
  });
});

// ---- injectTranslation -----------------------------------------------------

describe("injectTranslation", () => {
  it("注入译文，置 translated 清 translationStale", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const editor = {
      ...emptyEditorState(),
      sentences: {
        "ch001-b001-s001": {
          translated: false,
          textModified: false,
          tokensStale: false,
          translationStale: true,
          reviewNeeded: false,
        },
      },
    };
    const r = injectTranslation(ch, editor, "ch001-b001", "ch001-b001-s001", "译文");
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("译文"));
    expect(r.editor.sentences["ch001-b001-s001"]).toMatchObject({
      translated: true,
      translationStale: false,
    });
  });

  it("空译文清除 translation，translated=false", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a", tr("旧译"))])]);
    const r = injectTranslation(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001", "   ");
    expect(r.chapter.blocks[0].sentences[0].translation).toBeNull();
  });

  it("translator 默认 human，可覆盖", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = injectTranslation(
      ch,
      emptyEditorState(),
      "ch001-b001",
      "ch001-b001-s001",
      "译文",
      "ai",
    );
    expect(r.chapter.blocks[0].sentences[0].translation).toEqual(tr("译文", "ai"));
  });
});

// ---- splitBlock ------------------------------------------------------------

describe("splitBlock", () => {
  it("从指定句拆成两块，前块保留 id + 前半句，后块新 id + 后半句", () => {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "a"),
        sent("ch001-b001-s002", "b"),
        sent("ch001-b001-s003", "c"),
      ]),
    ]);
    const r = splitBlock(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s002");
    expect(r.chapter.blocks).toHaveLength(2);
    expect(r.chapter.blocks[0].id).toBe("ch001-b001");
    expect(r.chapter.blocks[0].sentences.map((s) => s.id)).toEqual(["ch001-b001-s001"]);
    expect(r.chapter.blocks[1].sentences.map((s) => s.id)).toEqual([
      "ch001-b001-s002",
      "ch001-b001-s003",
    ]);
    expectUnique(allIds(r.chapter));
  });

  it("切点在块首（idx=0）抛错（会留空块）", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a"), sent("ch001-b001-s002", "b")]),
    ]);
    expect(() => splitBlock(ch, emptyEditorState(), "ch001-b001", "ch001-b001-s001")).toThrow();
  });

  it("图片块拒绝拆分", () => {
    const ch = chapter([imageBlock("ch001-b001")]);
    expect(() => splitBlock(ch, emptyEditorState(), "ch001-b001", "x")).toThrow();
  });
});

// ---- mergeBlocks -----------------------------------------------------------

describe("mergeBlocks", () => {
  it("次块句追加到首块，次块 id 记 deletedIds", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a")]),
      textBlock("ch001-b002", [sent("ch001-b002-s001", "b")]),
    ]);
    const r = mergeBlocks(ch, emptyEditorState(), "ch001-b001", "ch001-b002");
    expect(r.chapter.blocks).toHaveLength(1);
    expect(r.chapter.blocks[0].sentences.map((s) => s.id)).toEqual([
      "ch001-b001-s001",
      "ch001-b002-s001",
    ]);
    expect(r.editor.deletedIds).toContain("ch001-b002");
    expectUnique(allIds(r.chapter));
  });

  it("非相邻块抛错", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a")]),
      textBlock("ch001-b002", [sent("ch001-b002-s001", "b")]),
      textBlock("ch001-b003", [sent("ch001-b003-s001", "c")]),
    ]);
    expect(() => mergeBlocks(ch, emptyEditorState(), "ch001-b001", "ch001-b003")).toThrow();
  });

  it("图片块拒绝合并", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a")]),
      imageBlock("ch001-b002"),
    ]);
    expect(() => mergeBlocks(ch, emptyEditorState(), "ch001-b001", "ch001-b002")).toThrow();
  });
});

// ---- insertBlock -----------------------------------------------------------

describe("insertBlock", () => {
  it("插入的文本块带一个空句（方案 A：文本块恒含句）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = insertBlock(ch, emptyEditorState(), "ch001-b001");
    expect(r.chapter.blocks).toHaveLength(2);
    const nb = r.chapter.blocks[1];
    expect(nb.sentences).toHaveLength(1);
    expect(nb.sentences[0].text).toBe("");
    expect(nb.sentences[0].id).toBe(`${nb.id}-s001`);
    expectUnique(allIds(r.chapter));
  });

  it("afterBlockId=null 插到章首", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = insertBlock(ch, emptyEditorState(), null);
    expect(r.chapter.blocks[1].id).toBe("ch001-b001");
  });

  it("拒绝插入 image 块（MVP）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    expect(() => insertBlock(ch, emptyEditorState(), null, "image")).toThrow();
  });

  it("可指定块类型 heading", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = insertBlock(ch, emptyEditorState(), "ch001-b001", "heading");
    expect(r.chapter.blocks[1].type).toBe("heading");
  });
});

// ---- deleteBlock -----------------------------------------------------------

describe("deleteBlock", () => {
  it("删块，块 id 与所有句 id 都记入 deletedIds", () => {
    const ch = chapter([
      textBlock("ch001-b001", [sent("ch001-b001-s001", "a"), sent("ch001-b001-s002", "b")]),
      textBlock("ch001-b002", [sent("ch001-b002-s001", "c")]),
    ]);
    const r = deleteBlock(ch, emptyEditorState(), "ch001-b001");
    expect(r.chapter.blocks).toHaveLength(1);
    expect(r.editor.deletedIds).toEqual(
      expect.arrayContaining(["ch001-b001", "ch001-b001-s001", "ch001-b001-s002"]),
    );
  });
});

// ---- setBlockType ----------------------------------------------------------

describe("setBlockType", () => {
  it("改块类型，句内容不变", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    const r = setBlockType(ch, emptyEditorState(), "ch001-b001", "heading");
    expect(r.chapter.blocks[0].type).toBe("heading");
    expect(r.chapter.blocks[0].sentences).toHaveLength(1);
  });

  it("拒绝改成 image", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    expect(() => setBlockType(ch, emptyEditorState(), "ch001-b001", "image")).toThrow();
  });

  it("拒绝对图片块改类型", () => {
    const ch = chapter([imageBlock("ch001-b001")]);
    expect(() => setBlockType(ch, emptyEditorState(), "ch001-b001", "paragraph")).toThrow();
  });
});

// ---- setBlockReviewNeeded --------------------------------------------------

describe("setBlockReviewNeeded", () => {
  it("置真写入块编辑态，置假 GC 掉 key（稀疏）", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a")])]);
    let r = setBlockReviewNeeded(ch, emptyEditorState(), "ch001-b001", true);
    expect(r.editor.blocks["ch001-b001"]).toMatchObject({ reviewNeeded: true });
    r = setBlockReviewNeeded(r.chapter, r.editor, "ch001-b001", false);
    expect(r.editor.blocks["ch001-b001"]).toBeUndefined();
  });
});

// ---- 稀疏 GC ---------------------------------------------------------------

describe("稀疏编辑态", () => {
  it("编辑态落回全默认时删除 key", () => {
    const ch = chapter([textBlock("ch001-b001", [sent("ch001-b001-s001", "a", tr("旧译"))])]);
    // 先注入译文（置 translated），再清空译文（应落回默认并 GC 掉 key）。
    let r: { chapter: Chapter; editor: EditorState } = { chapter: ch, editor: emptyEditorState() };
    r = injectTranslation(r.chapter, r.editor, "ch001-b001", "ch001-b001-s001", "新译");
    expect(r.editor.sentences["ch001-b001-s001"]).toBeDefined();
    r = injectTranslation(r.chapter, r.editor, "ch001-b001", "ch001-b001-s001", "");
    expect(r.editor.sentences["ch001-b001-s001"]).toBeUndefined();
  });
});

// ---- 纯函数不变量：绝不改动入参 --------------------------------------------
//
// 这是 useTranslateEditor「引用捕获快照」优化的 load-bearing 前提：撤销/重做栈不再
// 深拷贝，直接持有旧 chapter/editor 引用；一旦某个 edit 函数原地改了入参，栈内历史就会被
// 就地篡改，撤销将得到错误状态。此处对每个 edit 深冻结入参，任何原地写入都会抛 TypeError。
describe("纯函数不变量：不改动入参", () => {
  // 深冻结（递归 freeze 对象与数组），返回同一引用便于传参。
  function deepFreeze<T>(obj: T): T {
    if (obj && typeof obj === "object") {
      for (const v of Object.values(obj)) deepFreeze(v);
      Object.freeze(obj);
    }
    return obj;
  }

  function fixture() {
    const ch = chapter([
      textBlock("ch001-b001", [
        sent("ch001-b001-s001", "abcdef", tr("译1")),
        sent("ch001-b001-s002", "ghijkl", tr("译2")),
      ]),
      textBlock("ch001-b002", [sent("ch001-b002-s001", "mnopqr")]),
    ]);
    const editor = emptyEditorState();
    return { ch: deepFreeze(ch), editor: deepFreeze(editor) };
  }

  it("editSentenceText 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => editSentenceText(ch, editor, "ch001-b001", "ch001-b001-s001", "改")).not.toThrow();
  });
  it("splitSentence 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => splitSentence(ch, editor, "ch001-b001", "ch001-b001-s001", 3)).not.toThrow();
  });
  it("mergeSentences 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() =>
      mergeSentences(ch, editor, "ch001-b001", "ch001-b001-s001", "ch001-b001-s002"),
    ).not.toThrow();
  });
  it("insertSentence 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => insertSentence(ch, editor, "ch001-b001", "ch001-b001-s001")).not.toThrow();
  });
  it("deleteSentence 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => deleteSentence(ch, editor, "ch001-b001", "ch001-b001-s002")).not.toThrow();
  });
  it("injectTranslation 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() =>
      injectTranslation(ch, editor, "ch001-b001", "ch001-b001-s001", "新译"),
    ).not.toThrow();
  });
  it("splitBlock 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => splitBlock(ch, editor, "ch001-b001", "ch001-b001-s002")).not.toThrow();
  });
  it("mergeBlocks 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => mergeBlocks(ch, editor, "ch001-b001", "ch001-b002")).not.toThrow();
  });
  it("insertBlock 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => insertBlock(ch, editor, "ch001-b001")).not.toThrow();
  });
  it("deleteBlock 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => deleteBlock(ch, editor, "ch001-b001")).not.toThrow();
  });
  it("setBlockType 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => setBlockType(ch, editor, "ch001-b001", "heading")).not.toThrow();
  });
  it("setBlockReviewNeeded 不写冻结入参", () => {
    const { ch, editor } = fixture();
    expect(() => setBlockReviewNeeded(ch, editor, "ch001-b001", true)).not.toThrow();
  });
});
