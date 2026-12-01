// sentenceParts 单测：覆盖 token 切分的边界与格式不变量（token 偏移是句内 UTF-16 下标）。
import { describe, it, expect } from "vitest";
import { sentenceParts } from "./sentenceParts";
import type { Sentence, Token } from "../../../types/srpkg";

// 造 token 的小工具：只关心切分需要的 s/e/surface，其余字段填默认。
function tok(s: number, e: number, surface: string, phonetic: string | null = null): Token {
  return { s, e, surface, phonetic, lemma: null, pos: null };
}

function sentence(text: string, tokens: Token[]): Sentence {
  return { id: "s1", text, tokens, translation: null, indent: false, line_start: true };
}

describe("sentenceParts", () => {
  it("无 token 时整句作为单个文本片段返回", () => {
    const parts = sentenceParts(sentence("これは本です。", []));
    expect(parts).toEqual([{ kind: "text", text: "これは本です。" }]);
  });

  it("覆盖整句的连续 token 全部切成 token 片段，无空隙", () => {
    // 「猫が鳴く」→ 猫 / が / 鳴く（相邻、无缝）
    const s = sentence("猫が鳴く", [tok(0, 1, "猫"), tok(1, 2, "が"), tok(2, 4, "鳴く")]);
    const parts = sentenceParts(s);
    expect(parts).toEqual([
      { kind: "token", text: "猫", token: s.tokens[0] },
      { kind: "token", text: "が", token: s.tokens[1] },
      { kind: "token", text: "鳴く", token: s.tokens[2] },
    ]);
  });

  it("token 之间的空隙补成文本片段（标点未分词）", () => {
    // 「猫、犬」中的「、」不在任何 token 内，应作为文本片段夹在中间
    const s = sentence("猫、犬", [tok(0, 1, "猫"), tok(2, 3, "犬")]);
    const parts = sentenceParts(s);
    expect(parts).toEqual([
      { kind: "token", text: "猫", token: s.tokens[0] },
      { kind: "text", text: "、" },
      { kind: "token", text: "犬", token: s.tokens[1] },
    ]);
  });

  it("句首/句尾未被 token 覆盖的部分补成文本片段", () => {
    // 只有中间一个 token，首尾各留一段纯文本
    const s = sentence("　猫　", [tok(1, 2, "猫")]);
    const parts = sentenceParts(s);
    expect(parts).toEqual([
      { kind: "text", text: "　" },
      { kind: "token", text: "猫", token: s.tokens[0] },
      { kind: "text", text: "　" },
    ]);
  });

  it("乱序的 token 会按 s 升序重排后再切分", () => {
    // 故意逆序传入，结果应按位置顺序排列
    const t0 = tok(0, 1, "猫");
    const t1 = tok(1, 2, "が");
    const s = sentence("猫が", [t1, t0]);
    const parts = sentenceParts(s);
    expect(parts).toEqual([
      { kind: "token", text: "猫", token: t0 },
      { kind: "token", text: "が", token: t1 },
    ]);
  });

  it("切出的文本与 token.surface 一致（切分点落在正确的 UTF-16 下标）", () => {
    const s = sentence("東京タワー", [tok(0, 2, "東京"), tok(2, 5, "タワー")]);
    const parts = sentenceParts(s);
    const surfaces = parts
      .filter((p): p is { kind: "token"; text: string; token: Token } => p.kind === "token")
      .map((p) => p.text);
    expect(surfaces).toEqual(["東京", "タワー"]);
  });

  it("BMP 外字符（surrogate pair）：偏移按 UTF-16 code unit 计，一个 emoji 占两个单位", () => {
    // "𩸽" (U+29E3D) 是补充平面字符，占 2 个 UTF-16 code unit。
    // 句子 "魚𩸽" —— 魚 在 [0,1)，𩸽 在 [1,3)。
    const text = "魚𩸽";
    expect(text.length).toBe(3); // 确认 JS 字符串按 UTF-16 计长
    const s = sentence(text, [tok(0, 1, "魚"), tok(1, 3, "𩸽")]);
    const parts = sentenceParts(s);
    expect(parts).toEqual([
      { kind: "token", text: "魚", token: s.tokens[0] },
      { kind: "token", text: "𩸽", token: s.tokens[1] },
    ]);
  });
});
