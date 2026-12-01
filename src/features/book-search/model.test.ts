import { describe, expect, it } from "vitest";
import type { Block, Chapter } from "../../types/srpkg";
import { searchChapter } from "./model";

function paragraph(id: string, text: string): Block {
  return {
    id,
    type: "paragraph",
    sentences: [
      { id: `${id}-s`, text, tokens: [], translation: null, indent: false, line_start: true },
    ],
    image: null,
    translation: null,
    notes: [],
    gap_before: 0,
  };
}

describe("searchChapter", () => {
  it("passes over separator blocks without empty hits", () => {
    const separator: Block = { ...paragraph("sep", ""), type: "separator", sentences: [] };
    const chapter: Chapter = {
      chapter_id: "ch",
      blocks: [paragraph("a", "前の段落"), separator, paragraph("b", "後の段落")],
    };
    const meta = { id: "ch", title: "章", file: "content/ch.json", word_count: null };
    const hits = searchChapter(chapter, meta, "段落");
    expect(hits.map((hit) => hit.blockId)).toEqual(["a", "b"]);
    expect(searchChapter(chapter, meta, "*").length).toBe(0);
  });
});
