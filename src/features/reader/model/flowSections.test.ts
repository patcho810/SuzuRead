import { describe, expect, it } from "vitest";
import type { Block, Sentence } from "../../../types/srpkg";
import { sectionOfBlock, splitSections, targetBlockIndex } from "./flowSections";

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

function block(id: string, text: string, extra: Partial<Block> = {}): Block {
  return {
    id,
    type: "paragraph",
    sentences: [sentence(`${id}-s`, text, "译")],
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
    ...extra,
  };
}

describe("splitSections", () => {
  const blocks = ["a", "b", "c", "d", "e"].map((id) => block(id, "x".repeat(10)));

  it("groups blocks until the character budget is reached", () => {
    expect(splitSections(blocks, false, 20).map((s) => [s.start, s.end])).toEqual([
      [0, 2],
      [2, 4],
      [4, 5],
    ]);
  });

  it("counts translations only in bilingual mode", () => {
    expect(splitSections(blocks, true, 22)).toHaveLength(3);
    expect(splitSections(blocks, false, 22)).toHaveLength(2);
  });

  it("starts a new section at a forced page break", () => {
    const withBreak = [...blocks];
    withBreak[1] = block("b", "x", {
      layout: { page_break_before: true, page_break_after: false, align: "start", heading_level: null },
    });
    expect(splitSections(withBreak, false, 1000).map((s) => s.start)).toEqual([0, 1]);
  });

  it("starts a new section after a block that breaks the page after itself", () => {
    const withBreak = [...blocks];
    withBreak[0] = block("a", "x", {
      layout: { page_break_before: false, page_break_after: true, align: "start", heading_level: null },
    });
    expect(splitSections(withBreak, false, 1000).map((s) => s.start)).toEqual([0, 1]);
  });

  it("returns no sections for an empty chapter", () => {
    expect(splitSections([], false, 100)).toEqual([]);
  });
});

describe("locating blocks", () => {
  const blocks = [block("a", "one"), block("b", "two"), block("c", "three")];
  const sections = splitSections(blocks, false, 3);

  it("finds the section holding a block", () => {
    expect(sectionOfBlock(sections, 2)).toBe(2);
    expect(sectionOfBlock(sections, 99)).toBe(2);
  });

  it("prefers sentence ids, then block ids, then the chapter start", () => {
    expect(targetBlockIndex(blocks, { blockId: null, sentenceId: "c-s", offset: 0 })).toBe(2);
    expect(targetBlockIndex(blocks, { blockId: "b", sentenceId: "gone", offset: 0 })).toBe(1);
    expect(targetBlockIndex(blocks, { blockId: "gone", sentenceId: null, offset: 0 })).toBe(0);
  });
});
