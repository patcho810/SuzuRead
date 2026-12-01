import { describe, expect, it } from "vitest";
import type { Block, Sentence } from "../../../types/srpkg";
import {
  buildHistory,
  describeAsk,
  newRequestId,
  summarizeAnswer,
  toSentenceRef,
  type ChatMessage,
} from "./chatRequest";

function sentence(id: string, text: string, translation: string | null = null): Sentence {
  return {
    id,
    text,
    tokens: [],
    translation: translation ? { text: translation, translator: "human" } : null,
    indent: false,
    line_start: true,
  };
}

function block(id: string, sentences: Sentence[]): Block {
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

const question = (id: number, text: string): ChatMessage => ({
  id,
  role: "user",
  text,
  quote: null,
  ask: { kind: "question", text, focus: null },
});

const answer = (
  id: number,
  text: string,
  status: "done" | "cancelled" | "error" | "streaming" = "done",
): ChatMessage => ({ id, role: "assistant", text, status, error: null, finishReason: null });

describe("toSentenceRef", () => {
  const blocks = [
    block("b1", [sentence("s1", "一。"), sentence("s2", "二。", "二的译文")]),
    block("image", []),
    block("b2", [sentence("s3", "三。")]),
  ];

  it("takes neighbours across blocks and keeps the translation", () => {
    expect(toSentenceRef(blocks, blocks[0].sentences[1])).toEqual({
      text: "二。",
      translation: "二的译文",
      before: "一。",
      after: "三。",
    });
  });

  it("has no neighbours at chapter edges or for unknown sentences", () => {
    expect(toSentenceRef(blocks, blocks[0].sentences[0]).before).toBeNull();
    expect(toSentenceRef(blocks, blocks[2].sentences[0]).after).toBeNull();
    const stray = toSentenceRef(blocks, sentence("x", "外来句"));
    expect(stray.before).toBeNull();
    expect(stray.after).toBeNull();
  });
});

describe("buildHistory", () => {
  it("keeps only complete pairs with a finished answer", () => {
    const history = buildHistory([
      question(1, "问一"),
      answer(2, "答一"),
      question(3, "问二"),
      answer(4, "", "error"),
      question(5, "问三"),
      answer(6, "答了一半", "cancelled"),
      question(7, "问四"),
      answer(8, "进行中", "streaming"),
    ]);
    expect(history).toEqual([
      { role: "user", ask: { kind: "question", text: "问一", focus: null } },
      { role: "assistant", text: "答一" },
      { role: "user", ask: { kind: "question", text: "问三", focus: null } },
      { role: "assistant", text: "答了一半" },
    ]);
  });

  it("keeps the most recent pairs", () => {
    const messages = Array.from({ length: 10 }, (_, index) => [
      question(index * 2, `问${index}`),
      answer(index * 2 + 1, `答${index}`),
    ]).flat();
    const history = buildHistory(messages, 2);
    expect(history).toHaveLength(4);
    expect(history[1]).toEqual({ role: "assistant", text: "答8" });
    expect(history[3]).toEqual({ role: "assistant", text: "答9" });
  });
});

describe("describeAsk", () => {
  const ref = { text: "原文。", translation: null, before: null, after: null };

  it("labels sentence asks by mode and quotes the source", () => {
    expect(describeAsk({ kind: "sentence", sentence: ref }, "reading")).toEqual({
      text: "解析这句",
      quote: "原文。",
    });
    expect(describeAsk({ kind: "sentence", sentence: ref }, "translating").text).toBe(
      "给出翻译建议",
    );
  });

  it("quotes the focus sentence of a question", () => {
    expect(describeAsk({ kind: "question", text: "为什么？", focus: ref }, "reading")).toEqual({
      text: "为什么？",
      quote: "原文。",
    });
  });
});

describe("summarizeAnswer", () => {
  it("takes the first meaningful line without markdown markers", () => {
    expect(summarizeAnswer("\n### **整句译文**\n- 其他")).toBe("整句译文");
    expect(summarizeAnswer("1. `抜ける`：穿过")).toBe("抜ける：穿过");
  });

  it("truncates long lines by characters", () => {
    expect(summarizeAnswer("雪".repeat(70), 60)).toBe(`${"雪".repeat(60)}…`);
  });
});

describe("newRequestId", () => {
  it("matches the backend id format and never repeats", () => {
    const ids = new Set(Array.from({ length: 50 }, () => newRequestId()));
    expect(ids.size).toBe(50);
    for (const id of ids) expect(id).toMatch(/^[A-Za-z0-9_-]{1,64}$/);
  });
});
