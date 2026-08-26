import { describe, expect, it } from "vitest";
import type { Chapter } from "../../../types/srpkg";
import { buildTranslationRows } from "./translationRows";

describe("translation row alignment", () => {
  it("keeps each source sentence paired with its own target text in source order", () => {
    const chapter = {
      chapter_id: "c1",
      blocks: [
        {
          id: "b1",
          type: "paragraph",
          sentences: [
            {
              id: "s1",
              text: "雪国であった。",
              tokens: [],
              translation: { text: "这里是雪国。", translator: "human" },
              indent: false,
              line_start: true,
            },
            {
              id: "s2",
              text: "夜の底が白くなった。",
              tokens: [],
              translation: null,
              indent: false,
              line_start: true,
            },
          ],
          image: null,
          translation: null,
          notes: [],
          gap_before: 0,
        },
      ],
    } satisfies Chapter;
    expect(buildTranslationRows(chapter).map(({ source, target }) => [source, target])).toEqual([
      ["雪国であった。", "这里是雪国。"],
      ["夜の底が白くなった。", ""],
    ]);
  });
});
