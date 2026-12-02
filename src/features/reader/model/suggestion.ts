// AI 译文建议：从回答里取出【译文】一行，再与当前译文比对成「删去 / 新增 / 不变」的片段。
import DiffMatchPatch from "diff-match-patch";

export interface DiffPart {
  kind: "same" | "del" | "ins";
  text: string;
}

const dmp = new DiffMatchPatch();

/** 不用空格分词的语言按字比对，其余按词。 */
const BY_CHARACTER = /^(zh|ja|th|lo|km|my|bo)(\b|-|_)/i;
const MARKUP = /\*\*|__/g;
const LABEL = /^(?:[>#\-*+]\s*)*【译文】\s*[:：]?\s*/;

/**
 * 回答首个非空行以【译文】开头时，取出整句译文（同一行为空时取下一个非空行）；否则为 null。
 * 模型常给标签加粗，Markdown 的加粗记号先去掉。
 */
export function extractSuggestion(answer: string): string | null {
  const lines = answer
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(MARKUP, "").trim())
    .filter(Boolean);
  const label = lines[0]?.match(LABEL);
  if (!label) return null;
  const rest = lines[0].slice(label[0].length).trim();
  if (rest) return rest;
  return lines[1] && !LABEL.test(lines[1]) ? lines[1] : null;
}

/** 以当前译文为底比对建议；零碎的片段合并成可读的段落。没有译文时整句都是新增。 */
export function diffTranslation(current: string, suggestion: string, lang: string): DiffPart[] {
  const diffs = BY_CHARACTER.test(lang)
    ? dmp.diff_main(current, suggestion)
    : diffWords(current, suggestion);
  dmp.diff_cleanupSemantic(diffs);
  return diffs
    .filter(([, text]) => text)
    .map(([op, text]) => ({ kind: op === 0 ? "same" : op < 0 ? "del" : "ins", text }));
}

/** 按词比对：每个词（和每段空白、每个标点）编码成一个字符，比完再还原。 */
function diffWords(a: string, b: string): DiffMatchPatch.Diff[] {
  const tokens: string[] = [];
  const codes = new Map<string, string>();
  const encode = (text: string) =>
    (text.match(/\s+|[\p{L}\p{M}\p{N}_'’-]+|\S/gu) ?? [])
      .map((token) => {
        let code = codes.get(token);
        if (code === undefined) {
          code = String.fromCharCode(tokens.length);
          tokens.push(token);
          codes.set(token, code);
        }
        return code;
      })
      .join("");
  const diffs = dmp.diff_main(encode(a), encode(b), false);
  for (const diff of diffs) {
    let text = "";
    for (let index = 0; index < diff[1].length; index += 1)
      text += tokens[diff[1].charCodeAt(index)];
    diff[1] = text;
  }
  return diffs;
}
