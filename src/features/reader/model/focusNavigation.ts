import type { Block, Sentence } from "../../../types/srpkg";
import type { TextLocation } from "../../../types/layout";
import { sourceLines } from "../../book-layout/model/sourceLines";

export interface ReaderFocus {
  blockId: string;
  /** `null` means whole-block focus; a sentence id means sentence-level focus inside the block. */
  sentenceId: string | null;
}

export interface FocusTranslation {
  lines: string[];
  isHeading: boolean;
  /** Present only in sentence-level focus when the block has multiple sentences. */
  sentencePosition: { index: number; total: number } | null;
}

export function isFocusableBlock(block: Block): boolean {
  return block.sentences.length > 0 || block.type === "image";
}

export function focusableBlocks(blocks: Block[]): Block[] {
  return blocks.filter(isFocusableBlock);
}

/** Resolve an initial focus from a saved/search location, falling back to the first block. */
export function initialFocus(
  blocks: Block[],
  target?: TextLocation | "start" | "end" | null,
): ReaderFocus | null {
  const list = focusableBlocks(blocks);
  if (!list.length) return null;
  if (target === "end") {
    return { blockId: list[list.length - 1].id, sentenceId: null };
  }
  if (target && typeof target === "object") {
    if (target.sentenceId) {
      const owner = list.find((block) =>
        block.sentences.some((sentence) => sentence.id === target.sentenceId),
      );
      if (owner) {
        return {
          blockId: owner.id,
          sentenceId: owner.sentences.length > 1 ? target.sentenceId : null,
        };
      }
    }
    if (target.blockId) {
      const match = list.find((block) => block.id === target.blockId);
      if (match) return { blockId: match.id, sentenceId: null };
    }
  }
  return { blockId: list[0].id, sentenceId: null };
}

/** Up / Down: step to the previous or next block, always at whole-block granularity. */
export function stepFocusBlock(
  blocks: Block[],
  current: ReaderFocus | null,
  delta: -1 | 1,
): ReaderFocus | null {
  const list = focusableBlocks(blocks);
  if (!list.length) return null;
  if (!current) {
    return { blockId: delta > 0 ? list[0].id : list[list.length - 1].id, sentenceId: null };
  }
  const index = list.findIndex((block) => block.id === current.blockId);
  if (index < 0) return { blockId: list[0].id, sentenceId: null };
  const nextIndex = Math.min(list.length - 1, Math.max(0, index + delta));
  return { blockId: list[nextIndex].id, sentenceId: null };
}

/**
 * Left / Right: enter sentence-level focus inside the current block, then step across sentences.
 * From whole-block focus, Right enters the first sentence and Left enters the last sentence.
 * Crossing the start or end of a block continues smoothly into the adjacent block's sentence.
 */
export function stepFocusSentence(
  blocks: Block[],
  current: ReaderFocus | null,
  delta: -1 | 1,
): ReaderFocus | null {
  const list = focusableBlocks(blocks);
  if (!list.length) return null;
  if (!current) {
    const first = list[0];
    return { blockId: first.id, sentenceId: first.sentences[0]?.id ?? null };
  }
  const blockIndex = list.findIndex((block) => block.id === current.blockId);
  if (blockIndex < 0) {
    const first = list[0];
    return { blockId: first.id, sentenceId: first.sentences[0]?.id ?? null };
  }
  const block = list[blockIndex];

  if (current.sentenceId === null) {
    if (!block.sentences.length) return current;
    const targetSentence =
      delta > 0 ? block.sentences[0] : block.sentences[block.sentences.length - 1];
    return { blockId: block.id, sentenceId: targetSentence.id };
  }

  const sentenceIndex = block.sentences.findIndex((sentence) => sentence.id === current.sentenceId);
  if (sentenceIndex < 0) {
    return { blockId: block.id, sentenceId: block.sentences[0]?.id ?? null };
  }

  const nextSentenceIndex = sentenceIndex + delta;
  if (nextSentenceIndex >= 0 && nextSentenceIndex < block.sentences.length) {
    return { blockId: block.id, sentenceId: block.sentences[nextSentenceIndex].id };
  }

  // Cross into the adjacent block's edge sentence.
  const nextBlockIndex = blockIndex + delta;
  if (nextBlockIndex < 0 || nextBlockIndex >= list.length) {
    return current;
  }
  const nextBlock = list[nextBlockIndex];
  if (!nextBlock.sentences.length) {
    return { blockId: nextBlock.id, sentenceId: null };
  }
  const edgeSentence =
    delta > 0 ? nextBlock.sentences[0] : nextBlock.sentences[nextBlock.sentences.length - 1];
  return { blockId: nextBlock.id, sentenceId: edgeSentence.id };
}

/** Click inside focus mode: clicking another block focuses the block; clicking a sentence inside an already-focused multi-sentence block enters that sentence. */
export function focusOnClick(
  blocks: Block[],
  current: ReaderFocus | null,
  blockId: string,
  sentenceId: string | null,
): ReaderFocus | null {
  const block = blocks.find((item) => item.id === blockId);
  if (!block || !isFocusableBlock(block)) return current;
  if (
    current?.blockId === blockId &&
    sentenceId &&
    block.sentences.length > 1 &&
    block.sentences.some((sentence) => sentence.id === sentenceId)
  ) {
    if (current.sentenceId === sentenceId) {
      return { blockId, sentenceId: null };
    }
    return { blockId, sentenceId };
  }
  return { blockId, sentenceId: null };
}

/** Return the representative Sentence for AI context (exact focused sentence, or first sentence of the focused block). */
export function focusedSentenceOf(blocks: Block[], focus: ReaderFocus | null): Sentence | null {
  if (!focus) return null;
  const block = blocks.find((item) => item.id === focus.blockId);
  if (!block) return null;
  if (focus.sentenceId) {
    return (
      block.sentences.find((sentence) => sentence.id === focus.sentenceId) ??
      block.sentences[0] ??
      null
    );
  }
  return block.sentences[0] ?? null;
}

/** Resolve the translation lines to show for the active focus unit. */
export function resolveFocusTranslation(
  blocks: Block[],
  focus: ReaderFocus | null,
): FocusTranslation | null {
  if (!focus) return null;
  const block = blocks.find((item) => item.id === focus.blockId);
  if (!block) return null;

  if (block.type === "image") {
    const text = block.translation?.text.trim() ?? "";
    return {
      lines: text ? [text] : [],
      isHeading: false,
      sentencePosition: null,
    };
  }

  if (focus.sentenceId) {
    const index = block.sentences.findIndex((sentence) => sentence.id === focus.sentenceId);
    if (index >= 0) {
      const text = block.sentences[index].translation?.text.trim() ?? "";
      return {
        lines: text ? [text] : [],
        isHeading: block.type === "heading",
        sentencePosition:
          block.sentences.length > 1 ? { index: index + 1, total: block.sentences.length } : null,
      };
    }
  }

  const lines = sourceLines(block.sentences)
    .map((group) =>
      group
        .map((sentence) => sentence.translation?.text ?? "")
        .join("")
        .trim(),
    )
    .filter((line) => line.length > 0);
  return {
    lines,
    isHeading: block.type === "heading",
    sentencePosition: null,
  };
}

export interface EditableSentence {
  blockId: string;
  sentence: Sentence;
}

/**
 * The sentence whose translation the reader can edit for this focus: the focused sentence,
 * or the only sentence of a one-sentence block. Multi-sentence blocks and images have none.
 */
export function editableSentenceOf(
  blocks: Block[],
  focus: ReaderFocus | null,
): EditableSentence | null {
  if (!focus) return null;
  const block = blocks.find((item) => item.id === focus.blockId);
  if (!block || block.type === "image") return null;
  if (focus.sentenceId) {
    const sentence = block.sentences.find((item) => item.id === focus.sentenceId);
    return sentence ? { blockId: block.id, sentence } : null;
  }
  return block.sentences.length === 1 ? { blockId: block.id, sentence: block.sentences[0] } : null;
}
