import type { Block } from "../../../types/srpkg";
import type { TextLocation } from "../../../types/layout";

/** A contiguous run of blocks rendered (or discarded) together. */
export interface FlowSection {
  start: number;
  end: number;
  chars: number;
}

export type FlowTarget = TextLocation | "start" | "end";

export function blockChars(block: Block, bilingual: boolean): number {
  let chars = 0;
  for (const sentence of block.sentences) {
    chars += sentence.text.length;
    if (bilingual) chars += sentence.translation?.text.length ?? 0;
  }
  if (block.type === "image") chars += 400;
  if (block.type === "separator") chars += 40;
  return Math.max(1, chars);
}

/**
 * Split a chapter into sections of roughly `budget` characters.
 * A block that starts its own page — by its own break-before or the previous block's
 * break-after — always opens a new section, so a forced page never spans two windows.
 */
export function splitSections(blocks: Block[], bilingual: boolean, budget: number): FlowSection[] {
  const sections: FlowSection[] = [];
  let current: FlowSection | null = null;
  blocks.forEach((block, index) => {
    const chars = blockChars(block, bilingual);
    const forcedBreak =
      block.layout?.page_break_before || blocks[index - 1]?.layout?.page_break_after;
    if (!current || current.chars >= budget || forcedBreak) {
      current = { start: index, end: index, chars: 0 };
      sections.push(current);
    }
    current.end = index + 1;
    current.chars += chars;
  });
  return sections;
}

export function sectionOfBlock(sections: FlowSection[], blockIndex: number): number {
  const found = sections.findIndex((section) => blockIndex < section.end);
  return found < 0 ? Math.max(0, sections.length - 1) : found;
}

/** Block index addressed by a saved location; unknown ids fall back to the chapter start. */
export function targetBlockIndex(blocks: Block[], target: TextLocation): number {
  if (target.sentenceId) {
    const index = blocks.findIndex((block) =>
      block.sentences.some((sentence) => sentence.id === target.sentenceId),
    );
    if (index >= 0) return index;
  }
  return Math.max(
    0,
    blocks.findIndex((block) => block.id === target.blockId),
  );
}
