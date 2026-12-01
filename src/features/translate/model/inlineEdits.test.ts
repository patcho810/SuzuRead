// Spec 2.3 edit protection (docs/plans/rich-format-import.md §3): inline marks, inline images,
// new block layout fields and separator blocks must survive every existing edit operation.
import { describe, expect, it } from "vitest";
import type { Block, Chapter, Sentence } from "../../../types/srpkg";
import type { BlockLayout, InlineImage, InlineMark } from "../../../types/layout";
import { defaultBlockLayout, isDefaultLayout } from "../../../types/layout";
import { emptyEditorState } from "../../../types/editor";
import { isTextBoundary } from "../../book-layout/model/annotations";
import { markAttribute, normalizeMarks } from "../../book-layout/model/inlineMarks";
import {
  deleteBlock,
  editSentenceText,
  insertBlock,
  insertSentence,
  mergeBlocks,
  mergeSentences,
  setBlockType,
  splitBlock,
  splitSentence,
} from "./chapterEdits";
import { applyLineActions } from "./lineEdits";
import { applyFormatChoice, formatChoice } from "./blockFormat";
import { buildSourceMenu, menuAction } from "./sourceMenu";

const EMOJI = "\u{1F600}";

function sentence(
  id: string,
  text: string,
  marks: InlineMark[] = [],
  images: InlineImage[] = [],
): Sentence {
  const value: Sentence = { id, text, tokens: [], translation: null, indent: false, line_start: true };
  if (marks.length) value.marks = marks;
  if (images.length) value.inline_images = images;
  return value;
}

function block(id: string, sentences: Sentence[], layout?: BlockLayout | null): Block {
  return {
    id,
    type: "paragraph",
    sentences,
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
    layout: layout ?? null,
  };
}

function separator(id: string): Block {
  return { ...block(id, []), type: "separator" };
}

function chapter(...blocks: Block[]): Chapter {
  return { chapter_id: "ch", blocks };
}

const bold = (start: number, end: number): InlineMark => ({ start, end, kind: "bold" });
const size = (start: number, end: number, scale: number): InlineMark => ({
  start,
  end,
  kind: "size",
  scale,
});
const picture = (start: number, end: number): InlineImage => ({ start, end, src: "assets/g.png" });
const editor = emptyEditorState();
const only = (result: { chapter: Chapter }) => result.chapter.blocks[0].sentences;

/** The rules srpkg-core `validate_layout::check_inline` enforces on import and export. */
function assertValid(value: Chapter): void {
  for (const item of value.blocks) {
    for (const s of item.sentences) {
      const marks = s.marks ?? [];
      const images = [...(s.inline_images ?? [])].sort((a, b) => a.start - b.start);
      expect(marks.length).toBeLessThanOrEqual(256);
      expect(images.length).toBeLessThanOrEqual(256);
      for (const range of [...marks, ...images, ...(s.ruby ?? [])]) {
        expect(range.start).toBeLessThan(range.end);
        expect(range.end).toBeLessThanOrEqual(s.text.length);
        expect(isTextBoundary(s.text, range.start) && isTextBoundary(s.text, range.end)).toBe(true);
      }
      const groups = new Map<string, InlineMark[]>();
      for (const mark of marks)
        groups.set(markAttribute(mark), [...(groups.get(markAttribute(mark)) ?? []), mark]);
      for (const group of groups.values()) {
        group.sort((a, b) => a.start - b.start);
        for (let i = 1; i < group.length; i++)
          expect(group[i].start).toBeGreaterThanOrEqual(group[i - 1].end);
      }
      for (let i = 1; i < images.length; i++)
        expect(images[i].start).toBeGreaterThanOrEqual(images[i - 1].end);
      for (const image of images)
        for (const range of [...marks, ...(s.ruby ?? [])]) {
          const disjoint = range.end <= image.start || range.start >= image.end;
          const covers = range.start <= image.start && image.end <= range.end;
          expect(disjoint || covers).toBe(true);
        }
    }
  }
}

describe("normalizeMarks", () => {
  it("collapses ranges that an edit mapped onto the same characters", () => {
    const value = chapter(block("b", [sentence("s", "abcdef", [bold(1, 2), bold(4, 5)])]));
    const result = editSentenceText(value, editor, "b", "s", "X");
    expect(only(result)[0].marks).toEqual([bold(0, 1)]);
    assertValid(result.chapter);
  });

  it("merges contained and touching ranges of an on/off attribute", () => {
    expect(normalizeMarks([bold(0, 5), bold(1, 2)])).toEqual([bold(0, 5)]);
    expect(normalizeMarks([bold(0, 2), bold(2, 4)])).toEqual([bold(0, 4)]);
  });

  it("lets the later range win where values of one attribute conflict", () => {
    expect(normalizeMarks([size(0, 4, 1.5), size(2, 6, 2)])).toEqual([
      size(0, 2, 1.5),
      size(2, 6, 2),
    ]);
    // Identical ranges: the last one in input order wins.
    expect(normalizeMarks([size(0, 3, 1.5), size(0, 3, 2)])).toEqual([size(0, 3, 2)]);
    // Sup and sub are one attribute.
    expect(
      normalizeMarks([
        { start: 0, end: 3, kind: "sup" },
        { start: 2, end: 4, kind: "sub" },
      ]),
    ).toEqual([
      { start: 0, end: 2, kind: "sup" },
      { start: 2, end: 4, kind: "sub" },
    ]);
  });

  it("keeps different values apart and is idempotent", () => {
    const inputs: InlineMark[][] = [
      [size(0, 2, 1.5), size(2, 4, 2)],
      [bold(3, 9), bold(0, 4), size(1, 8, 1.2), size(2, 3, 2), { start: 0, end: 9, kind: "italic" }],
    ];
    for (const marks of inputs) {
      const once = normalizeMarks(marks);
      expect(normalizeMarks(once)).toEqual(once);
    }
    expect(normalizeMarks(inputs[0])).toHaveLength(2);
  });
});

describe("editing text keeps marks and images in place", () => {
  it("does not extend a mark with text typed against its edges", () => {
    const value = chapter(block("b", [sentence("s", "abc", [bold(1, 2)])]));
    expect(only(editSentenceText(value, editor, "b", "s", "aXbc"))[0].marks).toEqual([bold(2, 3)]);
    expect(only(editSentenceText(value, editor, "b", "s", "abXc"))[0].marks).toEqual([bold(1, 2)]);
  });

  it("extends a mark with text inserted or replaced inside it", () => {
    const value = chapter(block("b", [sentence("s", "abcd", [bold(1, 3)])]));
    expect(only(editSentenceText(value, editor, "b", "s", "abXcd"))[0].marks).toEqual([bold(1, 4)]);
    const emoji = chapter(block("b", [sentence("s", `a${EMOJI}b`, [bold(1, 3)])]));
    const replaced = editSentenceText(emoji, editor, "b", "s", "aZb");
    expect(only(replaced)[0].marks).toEqual([bold(1, 2)]);
    assertValid(replaced.chapter);
  });

  it("keeps offsets on character boundaries before a surrogate pair", () => {
    // The reviewer's reproduction: a mark on "B" after an emoji, then text typed at the start.
    const value = chapter(block("b", [sentence("s", `A${EMOJI}B`, [bold(3, 4)])]));
    const result = editSentenceText(value, editor, "b", "s", `ZA${EMOJI}B`);
    expect(only(result)[0].marks).toEqual([bold(4, 5)]);
    assertValid(result.chapter);
  });

  it("resolves collapsed values by their position before the edit, not their list order", () => {
    // The reviewer's reproduction: a valid but unsorted list; [4,5) comes later in the text.
    const value = chapter(block("b", [sentence("s", "abcdef", [size(4, 5, 2), size(1, 2, 1)])]));
    const result = editSentenceText(value, editor, "b", "s", "X");
    expect(only(result)[0].marks).toEqual([size(0, 1, 2)]);
    assertValid(result.chapter);
  });

  it("drops a mark whose text is deleted and leaves the input untouched", () => {
    const value = chapter(block("b", [sentence("s", "abcd", [bold(1, 3)])]));
    const before = structuredClone(value);
    const result = editSentenceText(value, editor, "b", "s", "ad");
    expect(only(result)[0].marks).toBeUndefined();
    expect(value).toEqual(before);
  });

  it("removes an image whose stand-in text is edited and moves the others", () => {
    const text = "a〓〓b";
    const value = chapter(block("b", [sentence("s", text, [], [picture(1, 3)])]));
    // Typed inside a two-character stand-in: the image no longer matches its text.
    expect(only(editSentenceText(value, editor, "b", "s", "a〓X〓b"))[0].inline_images)
      .toBeUndefined();
    expect(only(editSentenceText(value, editor, "b", "s", "a〓〓"))[0].inline_images)
      .toEqual([picture(1, 3)]);
    // Typed against either edge: the image stays and shifts.
    const before = editSentenceText(value, editor, "b", "s", "aX〓〓b");
    expect(only(before)[0].inline_images).toEqual([picture(2, 4)]);
    const after = editSentenceText(value, editor, "b", "s", "a〓〓Xb");
    expect(only(after)[0].inline_images).toEqual([picture(1, 3)]);
    assertValid(after.chapter);
  });
});

describe("splitting and merging", () => {
  it("splits marks at the cut", () => {
    const value = chapter(block("b", [sentence("s", "abcdef", [bold(1, 5)])]));
    const [first, second] = only(splitSentence(value, editor, "b", "s", 3));
    expect(first.marks).toEqual([bold(1, 3)]);
    expect(second.marks).toEqual([bold(0, 2)]);
  });

  it("moves a mark past a surrogate pair into the second half", () => {
    const value = chapter(block("b", [sentence("s", `A${EMOJI}B`, [bold(3, 4)])]));
    const result = splitSentence(value, editor, "b", "s", 3);
    const [first, second] = only(result);
    expect(first.marks).toBeUndefined();
    expect(second.marks).toEqual([bold(0, 1)]);
    assertValid(result.chapter);
  });

  it("refuses to cut through an image and splits at its edges", () => {
    const value = chapter(block("b", [sentence("s", "a〓〓b", [], [picture(1, 3)])]));
    expect(() => splitSentence(value, editor, "b", "s", 2)).toThrow();
    const [first, second] = only(splitSentence(value, editor, "b", "s", 1));
    expect(first.inline_images).toBeUndefined();
    expect(second.inline_images).toEqual([picture(0, 2)]);
  });

  it("shifts the second sentence's ranges and joins marks at the seam", () => {
    const value = chapter(
      block("b", [
        sentence("s1", "ab", [bold(1, 2)]),
        sentence("s2", "cd", [bold(0, 1)], [picture(1, 2)]),
      ]),
    );
    const result = mergeSentences(value, editor, "b", "s1", "s2");
    const [merged] = only(result);
    expect(merged.marks).toEqual([bold(1, 3)]);
    expect(merged.inline_images).toEqual([picture(3, 4)]);
    assertValid(result.chapter);
  });

  it("refuses a merge that would exceed the image limit, leaving the input as it was", () => {
    // The reviewer's reproduction: 128 + 129 images in two valid sentences.
    const images = (count: number) => Array.from({ length: count }, (_, i) => picture(i, i + 1));
    const value = chapter(
      block("b", [
        sentence("s1", "〓".repeat(128), [], images(128)),
        sentence("s2", "〓".repeat(129), [], images(129)),
      ]),
    );
    const before = structuredClone(value);
    expect(() => mergeSentences(value, editor, "b", "s1", "s2")).toThrow();
    expect(value).toEqual(before);
    // Exactly at the limit is fine.
    const atLimit = chapter(
      block("b", [
        sentence("s1", "〓".repeat(128), [], images(128)),
        sentence("s2", "〓".repeat(128), [], images(128)),
      ]),
    );
    const merged = mergeSentences(atLimit, editor, "b", "s1", "s2");
    expect(merged.chapter.blocks[0].sentences[0].inline_images).toHaveLength(256);
    assertValid(merged.chapter);
  });

  it("refuses a merge that would exceed the mark limit, leaving the input as it was", () => {
    const many = (count: number) => Array.from({ length: count }, (_, i) => bold(i * 2, i * 2 + 1));
    const text = "x".repeat(400);
    const value = chapter(
      block("b", [sentence("s1", text, many(200)), sentence("s2", text, many(200))]),
    );
    const before = structuredClone(value);
    expect(() => mergeSentences(value, editor, "b", "s1", "s2")).toThrow();
    expect(value).toEqual(before);
  });

  it("merges blocks without touching sentence offsets, keeping the first block's layout", () => {
    const first = block("b1", [sentence("s1", "ab", [bold(0, 1)])], {
      ...defaultBlockLayout(),
      start_indent: 2,
      scale: 1.4,
    });
    const second = block("b2", [sentence("s2", "cd", [bold(1, 2)])], {
      ...defaultBlockLayout(),
      text_indent: -1,
      page_break_after: true,
    });
    const result = mergeBlocks(chapter(first, second), editor, "b1", "b2");
    const merged = result.chapter.blocks[0];
    expect(merged.sentences.map((s) => s.marks)).toEqual([[bold(0, 1)], [bold(1, 2)]]);
    expect(merged.layout).toEqual({
      ...defaultBlockLayout(),
      start_indent: 2,
      scale: 1.4,
      page_break_after: true,
    });
    // A plain first block still picks up the second block's page break.
    const plain = mergeBlocks(chapter(block("b1", [sentence("s1", "a")]), second), editor, "b1", "b2");
    expect(plain.chapter.blocks[0].layout?.page_break_after).toBe(true);
  });

  it("copies paragraph-wide layout to both halves of a split block", () => {
    const layout: BlockLayout = {
      ...defaultBlockLayout(),
      align: "center",
      start_indent: 3,
      text_indent: -1,
      end_indent: 1,
      scale: 1.2,
      font: "gothic",
      no_wrap: true,
      page_break_before: true,
      page_break_after: true,
    };
    const value = chapter(block("ch-b001", [sentence("s1", "a"), sentence("s2", "b")], layout));
    const [head, tail] = splitBlock(value, editor, "ch-b001", "s2").chapter.blocks;
    const wide = { ...layout, page_break_before: false, page_break_after: false };
    expect(head.layout).toEqual({ ...wide, page_break_before: true });
    expect(tail.layout).toEqual({ ...wide, page_break_after: true });
  });
});

describe("bulk line clean-up", () => {
  it("maps a line's marks onto its rewritten text", () => {
    const value = chapter(block("ch-b001", [sentence("s", "## 見出し", [bold(3, 6)])]));
    const result = applyLineActions(
      value,
      editor,
      new Map([["s", { kind: "heading", level: 2, text: "見出し" }]]),
    );
    expect(result.chapter.blocks[0].sentences[0].marks).toEqual([bold(0, 3)]);
    assertValid(result.chapter);
  });
});

describe("separator blocks", () => {
  const value = chapter(
    block("ch-b001", [sentence("s1", "前")]),
    separator("ch-b002"),
    block("ch-b003", [sentence("s3", "后")]),
  );

  it("are never treated as text blocks", () => {
    expect(() => mergeBlocks(value, editor, "ch-b002", "ch-b003")).toThrow();
    expect(() => mergeBlocks(value, editor, "ch-b001", "ch-b002")).toThrow();
    expect(() => insertSentence(value, editor, "ch-b002", null)).toThrow();
    expect(() => setBlockType(value, editor, "ch-b002", "paragraph")).toThrow();
    expect(() => setBlockType(value, editor, "ch-b001", "separator")).toThrow();
    expect(() => insertBlock(value, editor, "ch-b001", "separator")).toThrow();
  });

  it("can be deleted by block id from the source menu", () => {
    const target = { blockId: "ch-b002", sentenceId: "", offset: null, ranges: [] };
    const keys = buildSourceMenu(value, target).flatMap((group) =>
      (group.children ?? []).map((item) => item.key),
    );
    expect(keys).toEqual(["delete-block"]);
    expect(menuAction(value, target, "delete-block")).toEqual({
      edit: { kind: "delete-block", blockId: "ch-b002" },
    });
    const result = deleteBlock(value, editor, "ch-b002");
    expect(result.chapter.blocks.map((b) => b.id)).toEqual(["ch-b001", "ch-b003"]);
    expect(result.editor.deletedIds).toContain("ch-b002");
  });

  it("offers no merge with a separator above", () => {
    const target = { blockId: "ch-b003", sentenceId: "s3", offset: 0, ranges: [] };
    const keys = buildSourceMenu(value, target).flatMap((group) =>
      (group.children ?? []).map((item) => item.key),
    );
    expect(keys).not.toContain("merge-prev-block");
  });
});

describe("paragraph format dialog", () => {
  it("keeps fields the dialog does not edit", () => {
    const imported: BlockLayout = {
      ...defaultBlockLayout(),
      start_indent: 3,
      scale: 1.4,
      no_wrap: true,
    };
    expect(applyFormatChoice(imported, formatChoice(imported))).toEqual(imported);
    expect(applyFormatChoice(imported, { ...formatChoice(imported), align: "center" })).toEqual({
      ...imported,
      align: "center",
    });
  });

  it("stores nothing for an all-default layout", () => {
    expect(applyFormatChoice(null, formatChoice(null))).toBeNull();
    expect(isDefaultLayout({ ...defaultBlockLayout(), no_wrap: true })).toBe(false);
    expect(isDefaultLayout({ ...defaultBlockLayout(), text_indent: 0 })).toBe(false);
    expect(isDefaultLayout(defaultBlockLayout())).toBe(true);
  });
});
