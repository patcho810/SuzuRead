import { describe, expect, it } from "vitest";
import type { Block, Sentence } from "../../../types/srpkg";
import {
  editableSentenceOf,
  focusOnClick,
  focusedSentenceOf,
  initialFocus,
  resolveFocusTranslation,
  stepFocusBlock,
  stepFocusSentence,
} from "./focusNavigation";

function makeSentence(id: string, text: string, translation?: string, lineStart = false): Sentence {
  return {
    id,
    text,
    tokens: [],
    translation: translation ? { text: translation, translator: "human" } : null,
    indent: false,
    line_start: lineStart,
  };
}

function makeBlock(id: string, sentences: Sentence[], type: Block["type"] = "paragraph"): Block {
  return {
    id,
    type,
    sentences,
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
  };
}

const sampleBlocks: Block[] = [
  makeBlock("b1", [makeSentence("b1-s1", "【ネバーランド】", "梦幻岛", true)], "heading"),
  makeBlock("b2", [
    makeSentence("b2-s1", "最近、僕の視界が妙なことになる。", "最近，我的视野发生了奇妙的变化。", true),
    makeSentence("b2-s2", "焦点が合わない。", "对不上焦。", true),
    makeSentence("b2-s3", "色素が薄くなる。", "色素变淡。", false),
  ]),
  makeBlock("b3", [makeSentence("b3-s1", "存在は現実的ではない", undefined, true)]),
];

describe("focusNavigation", () => {
  it("resolves initial focus from location or defaults to first block", () => {
    expect(initialFocus(sampleBlocks)).toEqual({ blockId: "b1", sentenceId: null });
    expect(initialFocus(sampleBlocks, "end")).toEqual({ blockId: "b3", sentenceId: null });
    expect(initialFocus(sampleBlocks, { blockId: "b2", sentenceId: null, offset: 0 })).toEqual({
      blockId: "b2",
      sentenceId: null,
    });
    expect(initialFocus(sampleBlocks, { blockId: "b2", sentenceId: "b2-s2", offset: 0 })).toEqual({
      blockId: "b2",
      sentenceId: "b2-s2",
    });
    // Single-sentence block stays at block-level granularity.
    expect(initialFocus(sampleBlocks, { blockId: "b1", sentenceId: "b1-s1", offset: 0 })).toEqual({
      blockId: "b1",
      sentenceId: null,
    });
  });

  it("steps blocks with Up/Down and resets to whole-block focus", () => {
    const start = { blockId: "b2", sentenceId: "b2-s2" };
    expect(stepFocusBlock(sampleBlocks, start, 1)).toEqual({ blockId: "b3", sentenceId: null });
    expect(stepFocusBlock(sampleBlocks, start, -1)).toEqual({ blockId: "b1", sentenceId: null });
    // Clamps at ends.
    expect(stepFocusBlock(sampleBlocks, { blockId: "b1", sentenceId: null }, -1)).toEqual({
      blockId: "b1",
      sentenceId: null,
    });
    expect(stepFocusBlock(sampleBlocks, { blockId: "b3", sentenceId: null }, 1)).toEqual({
      blockId: "b3",
      sentenceId: null,
    });
  });

  it("enters sentence-level focus with Left/Right and crosses block boundaries smoothly", () => {
    const block2 = { blockId: "b2", sentenceId: null };
    const s1 = stepFocusSentence(sampleBlocks, block2, 1);
    expect(s1).toEqual({ blockId: "b2", sentenceId: "b2-s1" });

    const s2 = stepFocusSentence(sampleBlocks, s1, 1);
    expect(s2).toEqual({ blockId: "b2", sentenceId: "b2-s2" });

    const s3 = stepFocusSentence(sampleBlocks, s2, 1);
    expect(s3).toEqual({ blockId: "b2", sentenceId: "b2-s3" });

    // Crosses into next block's first sentence.
    const nextBlock = stepFocusSentence(sampleBlocks, s3, 1);
    expect(nextBlock).toEqual({ blockId: "b3", sentenceId: "b3-s1" });

    // From block-level, Left enters last sentence of current block.
    expect(stepFocusSentence(sampleBlocks, block2, -1)).toEqual({
      blockId: "b2",
      sentenceId: "b2-s3",
    });

    // Crossing backward from first sentence moves to previous block's last sentence.
    expect(stepFocusSentence(sampleBlocks, s1, -1)).toEqual({
      blockId: "b1",
      sentenceId: "b1-s1",
    });
  });

  it("handles click focus for block switching and in-block sentence toggling", () => {
    // Clicking another block selects it at block level.
    expect(focusOnClick(sampleBlocks, { blockId: "b1", sentenceId: null }, "b2", "b2-s2")).toEqual({
      blockId: "b2",
      sentenceId: null,
    });
    // Clicking a sentence inside already-focused multi-sentence block enters that sentence.
    expect(focusOnClick(sampleBlocks, { blockId: "b2", sentenceId: null }, "b2", "b2-s2")).toEqual({
      blockId: "b2",
      sentenceId: "b2-s2",
    });
    // Clicking the same sentence again returns to whole-block focus.
    expect(
      focusOnClick(sampleBlocks, { blockId: "b2", sentenceId: "b2-s2" }, "b2", "b2-s2"),
    ).toEqual({
      blockId: "b2",
      sentenceId: null,
    });
  });

  it("resolves block and sentence translations accurately", () => {
    expect(resolveFocusTranslation(sampleBlocks, { blockId: "b1", sentenceId: null })).toEqual({
      lines: ["梦幻岛"],
      isHeading: true,
      sentencePosition: null,
    });
    // Block b2 has two source lines: [s1], [s2, s3].
    expect(resolveFocusTranslation(sampleBlocks, { blockId: "b2", sentenceId: null })).toEqual({
      lines: ["最近，我的视野发生了奇妙的变化。", "对不上焦。色素变淡。"],
      isHeading: false,
      sentencePosition: null,
    });
    // Sentence-level inside b2.
    expect(resolveFocusTranslation(sampleBlocks, { blockId: "b2", sentenceId: "b2-s2" })).toEqual({
      lines: ["对不上焦。"],
      isHeading: false,
      sentencePosition: { index: 2, total: 3 },
    });
    // Untranslated block returns empty lines.
    expect(resolveFocusTranslation(sampleBlocks, { blockId: "b3", sentenceId: null })).toEqual({
      lines: [],
      isHeading: false,
      sentencePosition: null,
    });
    expect(focusedSentenceOf(sampleBlocks, { blockId: "b2", sentenceId: null })?.id).toBe("b2-s1");
    expect(focusedSentenceOf(sampleBlocks, { blockId: "b2", sentenceId: "b2-s3" })?.id).toBe(
      "b2-s3",
    );
  });

  it("finds the sentence whose translation can be edited", () => {
    const image = makeBlock("img", [], "image");
    const blocks = [...sampleBlocks, image];
    // Sentence focus edits that sentence.
    expect(editableSentenceOf(blocks, { blockId: "b2", sentenceId: "b2-s2" })?.sentence.id).toBe(
      "b2-s2",
    );
    // A one-sentence block edits its sentence even at block focus (click focuses blocks).
    expect(editableSentenceOf(blocks, { blockId: "b1", sentenceId: null })).toMatchObject({
      blockId: "b1",
      sentence: { id: "b1-s1" },
    });
    // Multi-sentence block focus, images, unknown blocks and no focus are read-only.
    expect(editableSentenceOf(blocks, { blockId: "b2", sentenceId: null })).toBeNull();
    expect(editableSentenceOf(blocks, { blockId: "img", sentenceId: null })).toBeNull();
    expect(editableSentenceOf(blocks, { blockId: "missing", sentenceId: null })).toBeNull();
    expect(editableSentenceOf(blocks, null)).toBeNull();
  });
});
