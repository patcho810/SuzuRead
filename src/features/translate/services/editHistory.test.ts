import { describe, expect, it } from "vitest";
import { emptyEditorState } from "../../../types/editor";
import type { EditSnapshot } from "./editHistory";
import { useEditHistory } from "./editHistory";

function snapshot(id: string): EditSnapshot {
  return {
    chapterFile: "chapter.json",
    chapter: { chapter_id: id, blocks: [] },
    editor: emptyEditorState(),
  };
}

describe("useEditHistory", () => {
  it("keeps the configured undo limit", () => {
    const history = useEditHistory(2);
    history.record(snapshot("a"));
    history.record(snapshot("b"));
    history.record(snapshot("c"));

    expect(history.undo(snapshot("current"), "chapter.json")?.chapter.chapter_id).toBe("c");
    expect(history.undo(snapshot("current"), "chapter.json")?.chapter.chapter_id).toBe("b");
    expect(history.undo(snapshot("current"), "chapter.json")).toBeNull();
  });

  it("clears redo when a new edit is recorded", () => {
    const history = useEditHistory();
    history.record(snapshot("a"));
    history.undo(snapshot("b"), "chapter.json");
    expect(history.canRedo.value).toBe(true);

    history.record(snapshot("c"));
    expect(history.canRedo.value).toBe(false);
  });
});
