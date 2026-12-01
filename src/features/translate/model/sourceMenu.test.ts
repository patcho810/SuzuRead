import { describe, expect, it } from "vitest";
import type { Block, Chapter, Sentence } from "../../../types/srpkg";
import { buildSourceMenu, menuAction, nextAnnotationId, type SourceTarget } from "./sourceMenu";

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

const chapter: Chapter = {
  chapter_id: "c1",
  blocks: [
    block("b1", [sentence("s1", "吾輩は猫である。")]),
    block("b2", [
      sentence("s2", "名前はまだ無い。", {
        ruby: [{ id: "ruby-3", start: 0, end: 2, text: "なまえ", style: "above" }],
      }),
      sentence("s3", "どこで生れたか。", { line_start: false }),
    ], { notes: [{ id: "note-1", text: "双关", anchor: null, ranges: [{ sentence_id: "s3", start: 0, end: 3 }] }] }),
  ],
};

const at = (sentenceId: string, blockId: string, offset: number | null = null, ranges = []) =>
  ({ blockId, sentenceId, offset, ranges }) as SourceTarget;

const keys = (target: SourceTarget) =>
  buildSourceMenu(chapter, target).flatMap((group) =>
    (group.children as { key: string; disabled?: boolean }[]).map((item) =>
      item.disabled ? `${item.key}(off)` : item.key,
    ),
  );

describe("source context menu", () => {
  it("offers only the structure actions that apply here", () => {
    const first = keys(at("s1", "b1", 0));
    expect(first).toContain("split-sentence(off)");
    expect(first).not.toContain("merge-next");
    expect(first).not.toContain("toggle-line");
    expect(first).not.toContain("merge-prev-block");
    expect(first).not.toContain("split-block");

    const inner = keys(at("s3", "b2", 2));
    expect(inner).toEqual(expect.arrayContaining(["split-sentence", "toggle-line", "split-block", "merge-prev-block"]));
  });

  it("lists annotations under the caret and selection actions", () => {
    expect(keys(at("s2", "b2", 1))).toEqual(
      expect.arrayContaining(["edit-ruby:ruby-3", "remove-ruby:ruby-3"]),
    );
    expect(keys(at("s3", "b2", 1))).toEqual(expect.arrayContaining(["edit-note:note-1"]));
    const crossBlock = at("s1", "b1", null, [
      { sentence_id: "s1", start: 0, end: 2 },
      { sentence_id: "s2", start: 0, end: 2 },
    ] as never);
    expect(keys(crossBlock)).toEqual(
      expect.arrayContaining(["add-note(off)", "add-ruby(off)", "heading-selection(off)"]),
    );
  });

  it("maps keys to edits on the targeted sentence", () => {
    expect(menuAction(chapter, at("s3", "b2", 4), "split-sentence")).toEqual({
      edit: { kind: "split-sentence", blockId: "b2", sentenceId: "s3", offset: 4 },
    });
    expect(menuAction(chapter, at("s3", "b2"), "toggle-line")).toEqual({
      edit: { kind: "line-start", blockId: "b2", sentenceId: "s3", value: true },
    });
    expect(menuAction(chapter, at("s2", "b2"), "merge-prev-block")).toEqual({
      edit: { kind: "merge-blocks", firstId: "b1", secondId: "b2" },
    });
    expect(menuAction(chapter, at("s2", "b2"), "edit-ruby:ruby-3")).toMatchObject({
      annotation: { kind: "ruby", id: "ruby-3", text: "なまえ" },
    });
  });

  it("allocates fresh annotation ids", () => {
    expect(nextAnnotationId(chapter, "note")).toBe("note-2");
    expect(nextAnnotationId(chapter, "ruby")).toBe("ruby-4");
  });
});
