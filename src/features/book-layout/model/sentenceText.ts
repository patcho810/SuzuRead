import type { Sentence } from "../../../types/srpkg";
import { sourceLines } from "./sourceLines";

export interface SentenceTextRange {
  sentenceId: string;
  start: number;
  end: number;
}

/** Text offsets are stable even when pagination groups sentences differently. */
export function sentenceText(sentences: Sentence[], kind: "source" | "translation") {
  let text = "";
  let lineCount = 0;
  const ranges: SentenceTextRange[] = [];
  for (const line of sourceLines(sentences)) {
    const parts = line.map((sentence) => ({
      sentenceId: sentence.id,
      text: kind === "source" ? sentence.text : (sentence.translation?.text ?? ""),
    }));
    if (kind === "translation" && parts.every((part) => !part.text)) continue;
    if (lineCount++) text += "\n";
    for (const part of parts) {
      const start = text.length;
      text += part.text;
      ranges.push({ sentenceId: part.sentenceId, start, end: text.length });
    }
  }
  return { text, ranges };
}
