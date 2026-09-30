import { describe, expect, it } from "vitest";
import type { HistorySource } from "../../api/history";
import { historyLocation, historySourceRoute } from "./historyLocation";

const source: HistorySource = {
  libraryId: "book",
  projectId: null,
  sourceTitle: "雪国",
  chapterId: "c1",
  chapterFile: "content/ch01.json",
  chapterTitle: "第一章",
  blockId: "b1",
  sentenceId: "s1",
};
describe("history locations", () => {
  it("routes to a book or project while preserving the chapter and sentence", () => {
    expect(historySourceRoute(source)).toMatchObject({
      name: "reader",
      params: { libraryId: "book" },
      query: { chapterId: "c1", sentenceId: "s1" },
    });
    expect(historySourceRoute({ ...source, libraryId: null, projectId: "project" })).toMatchObject({
      name: "translate",
      params: { projectId: "project" },
      query: { chapterFile: "content/ch01.json" },
    });
  });
  it("does not offer navigation after the source has been deleted", () => {
    expect(historySourceRoute({ ...source, libraryId: null })).toBeNull();
  });
  it("ignores array query parameters instead of treating them as paths", () => {
    expect(historyLocation({ chapterFile: ["a", "b"], chapterId: "c1" })).toEqual({
      chapterId: "c1",
      chapterFile: null,
      blockId: null,
      sentenceId: null,
    });
  });
});
