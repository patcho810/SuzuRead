import { ref, shallowRef } from "vue";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { emptyEditorState } from "../../../types/editor";
import type { Chapter } from "../../../types/srpkg";
import { useTranslateEditor } from "./useTranslateEditor";

function chapterFixture(): Chapter {
  return {
    chapter_id: "ch-1",
    blocks: [
      {
        id: "b-1",
        type: "paragraph",
        sentences: [
          {
            id: "s-1",
            text: "原文",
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
  };
}

describe("translate editor", () => {
  beforeEach(() => {
    vi.stubGlobal("crypto", { randomUUID: () => "fixed-id" });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("applies pure edits and restores snapshots through undo and redo", () => {
    const chapter = shallowRef<Chapter | null>(chapterFixture());
    const editor = ref(emptyEditorState());
    const markDirty = vi.fn();
    const editing = useTranslateEditor({
      chapter,
      editor,
      currentChapterFile: ref("chapter-1.json"),
      markDirty,
    });

    editing.injectTranslation("b-1", "s-1", "译文");
    expect(chapter.value?.blocks[0].sentences[0].translation?.text).toBe("译文");
    expect(editing.canUndo.value).toBe(true);

    editing.undo();
    expect(chapter.value?.blocks[0].sentences[0].translation).toBeNull();
    expect(editing.canRedo.value).toBe(true);

    editing.redo();
    expect(chapter.value?.blocks[0].sentences[0].translation?.text).toBe("译文");
    expect(markDirty).toHaveBeenCalledTimes(3);
  });

  it("keeps glossary changes outside chapter history while marking the session dirty", () => {
    const editor = ref(emptyEditorState());
    const markDirty = vi.fn();
    const editing = useTranslateEditor({
      chapter: shallowRef<Chapter | null>(chapterFixture()),
      editor,
      currentChapterFile: ref("chapter-1.json"),
      markDirty,
    });

    const id = editing.addGlossaryEntry({ term: "猫", gloss: "猫" });
    editing.updateGlossaryEntry(id, { gloss: "小猫" });

    expect(id).toBe("g-fixed-id");
    expect(editing.glossary.value).toEqual([
      { id, term: "猫", reading: null, gloss: "小猫", note: null },
    ]);
    expect(editing.canUndo.value).toBe(false);

    editing.removeGlossaryEntry(id);
    expect(editing.glossary.value).toEqual([]);
    expect(markDirty).toHaveBeenCalledTimes(3);
  });
});
