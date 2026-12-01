import { describe, expect, it } from "vitest";
import type { Chapter, Sentence } from "../../../types/srpkg";
import { draftRequest, draftResults, parseNumbered, planDraft } from "./draftPlan";

function sentence(id: string, text: string, translation?: string): Sentence {
  return {
    id,
    text,
    tokens: [],
    translation: translation ? { text: translation, translator: "human" } : null,
    indent: false,
    line_start: true,
  };
}

function chapter(sentences: Sentence[]): Chapter {
  return {
    chapter_id: "c",
    blocks: [
      {
        id: "b",
        type: "paragraph",
        sentences,
        image: null,
        translation: null,
        notes: [],
        gap_before: 0,
      },
    ],
  };
}

describe("planDraft", () => {
  it("covers only untranslated, non-empty sentences", () => {
    const plan = planDraft(
      chapter([sentence("a", "一。"), sentence("b", "二。", "二。"), sentence("c", "  "), sentence("d", "四。")]),
      "all",
      null,
    );
    expect(plan).toEqual({ batches: [["a", "d"]], sentences: 2, chars: 4 });
  });

  it("splits batches by the character budget", () => {
    const long = (id: string) => sentence(id, "あ".repeat(700));
    const plan = planDraft(chapter([long("a"), long("b"), long("c")]), "all", null);
    expect(plan.batches).toEqual([["a", "b"], ["c"]]);
  });

  it("starts at the current sentence and stops after the limit", () => {
    const many = Array.from({ length: 260 }, (_, i) => sentence(`s${i}`, "文。"));
    const plan = planDraft(chapter(many), "from-here", "s10");
    expect(plan.sentences).toBe(200);
    expect(plan.batches[0][0]).toBe("s10");
    const ids = plan.batches.flat();
    expect(ids[ids.length - 1]).toBe("s209");
  });
});

describe("draftRequest", () => {
  it("sends the batch with the sentences just before it as context", () => {
    const request = draftRequest(
      chapter([sentence("a", "前。", "前文。"), sentence("b", "次。"), sentence("c", "後。")]),
      ["b", "c"],
      { requestId: "r", sourceLang: "ja", targetLang: "zh-CN", title: null, brief: "", glossary: [] },
    );
    expect(request.sentences).toEqual(["次。", "後。"]);
    expect(request.context).toEqual([{ source: "前。", translation: "前文。" }]);
  });
});

describe("parsing the answer", () => {
  it("reads numbered lines, tolerating full-width brackets and wrapped lines", () => {
    const parsed = parseNumbered("前言\n[1] 第一句。\n［2］第二句，\n接着写。\n【3】 第三句。");
    expect([...parsed]).toEqual([
      [1, "第一句。"],
      [2, "第二句，\n接着写。"],
      [3, "第三句。"],
    ]);
  });

  it("leaves sentences the model skipped untranslated", () => {
    expect(draftResults(["a", "b", "c"], "[1] 一\n[3] 三\n[9] 多余")).toEqual({
      items: [
        { sentenceId: "a", text: "一" },
        { sentenceId: "c", text: "三" },
      ],
      missing: 1,
    });
  });
});
