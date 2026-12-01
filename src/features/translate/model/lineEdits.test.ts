import { describe, expect, it } from "vitest";
import type { Block, Chapter, Sentence } from "../../../types/srpkg";
import { emptyEditorState } from "../../../types/editor";
import { applyLineActions, chapterLines, type LineAction } from "./lineEdits";

function sentence(id: string, text: string, extra: Partial<Sentence> = {}): Sentence {
  return { id, text, tokens: [], translation: null, indent: false, line_start: true, ...extra };
}

function block(id: string, sentences: Sentence[], extra: Partial<Block> = {}): Block {
  return {
    id,
    type: "paragraph",
    sentences,
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
    ...extra,
  };
}

function fixture(): Chapter {
  return {
    chapter_id: "c",
    blocks: [
      block("c-b001", [sentence("s1", "# 第一章")]),
      block("c-b002", [
        sentence("s2", "一行目。"),
        sentence("s3", "続き。", { line_start: false }),
        sentence("s4", "### 第2页"),
        sentence("s5", "三行目。", { translation: { text: "第三行。", translator: "human" } }),
      ]),
    ],
  };
}

function deepFreeze<T>(value: T): T {
  if (value && typeof value === "object") {
    Object.values(value).forEach(deepFreeze);
    Object.freeze(value);
  }
  return value;
}

const actions = (entries: [string, LineAction][]) => new Map(entries);

describe("chapterLines", () => {
  it("groups sentences into source lines and flags what bulk edits must skip", () => {
    const chapter = fixture();
    chapter.blocks[1].notes = [
      { id: "n", text: "注", anchor: null, ranges: [{ sentence_id: "s5", start: 0, end: 1 }] },
    ];
    const lines = chapterLines(chapter);
    expect(lines.map((line) => [line.id, line.text, line.alone, line.annotated])).toEqual([
      ["s1", "# 第一章", true, false],
      ["s2", "一行目。続き。", false, false],
      ["s4", "### 第2页", false, false],
      ["s5", "三行目。", false, true],
    ]);
  });
});

describe("applyLineActions", () => {
  it("deletes lines, removing a block that becomes empty", () => {
    const result = applyLineActions(
      fixture(),
      emptyEditorState(),
      actions([
        ["s1", { kind: "delete" }],
        ["s4", { kind: "delete" }],
      ]),
    );
    expect(result.chapter.blocks.map((b) => b.sentences.map((s) => s.id))).toEqual([
      ["s2", "s3", "s5"],
    ]);
    expect(result.editor.deletedIds).toEqual(expect.arrayContaining(["s1", "c-b001", "s4"]));
  });

  it("lifts a line out of its paragraph as a heading block", () => {
    const result = applyLineActions(
      fixture(),
      emptyEditorState(),
      actions([["s4", { kind: "heading", level: 3, text: "第2页" }]]),
    );
    const [, before, heading, after] = result.chapter.blocks;
    expect([before.id, heading.id, after.id]).toEqual(["c-b002", "c-b003", "c-b004"]);
    expect(before.sentences.map((s) => s.id)).toEqual(["s2", "s3"]);
    expect(heading).toMatchObject({ type: "heading", layout: { heading_level: 3 } });
    expect(heading.sentences[0].text).toBe("第2页");
    expect(after.sentences[0].translation?.text).toBe("第三行。");
    expect(result.editor.sentences.s4).toEqual({ textModified: true, tokensStale: true });
  });

  it("keeps a heading already alone in its block in place", () => {
    const result = applyLineActions(
      fixture(),
      emptyEditorState(),
      actions([["s1", { kind: "heading", level: 1, text: "第一章" }]]),
    );
    expect(result.chapter.blocks[0]).toMatchObject({ id: "c-b001", type: "heading" });
    expect(result.chapter.blocks).toHaveLength(2);
  });

  it("rewrites a line into one sentence, joining its translations", () => {
    const chapter = fixture();
    chapter.blocks[1].sentences[0].translation = { text: "第一行。", translator: "ai" };
    chapter.blocks[1].sentences[1].translation = { text: "继续。", translator: "ai" };
    const result = applyLineActions(
      chapter,
      emptyEditorState(),
      actions([["s2", { kind: "text", text: "一行目続き" }]]),
    );
    const [first, next] = result.chapter.blocks[1].sentences;
    expect(first).toMatchObject({
      id: "s2",
      text: "一行目続き",
      translation: { text: "第一行。继续。", translator: "ai" },
    });
    expect(next.id).toBe("s4");
    expect(result.editor.deletedIds).toContain("s3");
  });

  it("never mutates its inputs", () => {
    const chapter = deepFreeze(fixture());
    const editor = deepFreeze(emptyEditorState());
    expect(() =>
      applyLineActions(
        chapter,
        editor,
        actions([
          ["s1", { kind: "delete" }],
          ["s2", { kind: "text", text: "x" }],
          ["s4", { kind: "heading", level: null }],
        ]),
      ),
    ).not.toThrow();
  });
});
