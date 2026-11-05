import type { Sentence } from "../../../types/srpkg";

/** Preserve hard source breaks while keeping sentence IDs available for lookup and editing. */
export function sourceLines(sentences: Sentence[]): Sentence[][] {
  const lines: Sentence[][] = [];
  for (const sentence of sentences) {
    if (sentence.line_start !== false || lines.length === 0) lines.push([sentence]);
    else lines[lines.length - 1].push(sentence);
  }
  return lines;
}
