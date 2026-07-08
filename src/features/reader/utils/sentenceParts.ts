// 把一个 Sentence 切成「纯文本 / token」片段序列，供正文区逐段渲染。
// 纯函数、零 UI 依赖：token 偏移是句内 UTF-16 code unit 下标（见 srpkg.ts / 格式不变量），
// 直接用 String.prototype.slice 切分即可（JS 字符串本身就是 UTF-16 索引）。
import type { Sentence, Token } from "../../../types/srpkg";

export type SentencePart =
  | { kind: "text"; text: string }
  | { kind: "token"; text: string; token: Token };

export function sentenceParts(sentence: Sentence): SentencePart[] {
  if (!sentence.tokens.length) {
    return [{ kind: "text", text: sentence.text }];
  }

  const parts: SentencePart[] = [];
  let cursor = 0;
  // 不信任入参顺序：按起点排序后线性扫描，token 之间的空隙补成纯文本片段。
  const tokens = [...sentence.tokens].sort((a, b) => a.s - b.s);
  for (const token of tokens) {
    if (token.s > cursor) {
      parts.push({ kind: "text", text: sentence.text.slice(cursor, token.s) });
    }
    parts.push({ kind: "token", text: sentence.text.slice(token.s, token.e), token });
    cursor = token.e;
  }
  if (cursor < sentence.text.length) {
    parts.push({ kind: "text", text: sentence.text.slice(cursor) });
  }
  return parts;
}
