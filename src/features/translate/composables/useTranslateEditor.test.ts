import { ref, shallowRef } from "vue";
import { describe, expect, it, vi } from "vitest";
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

  it("writes a batch of AI drafts as one undoable step", () => {
    const chapter = shallowRef<Chapter | null>(chapterFixture());
    const editing = useTranslateEditor({
      chapter,
      editor: ref(emptyEditorState()),
      currentChapterFile: ref("chapter-1.json"),
      markDirty: vi.fn(),
    });
    const [first] = chapter.value!.blocks[0].sentences;
    editing.injectTranslations([{ blockId: "b-1", sentenceId: first.id, text: "AI 稿" }], "ai");
    expect(chapter.value?.blocks[0].sentences[0].translation).toEqual({ text: "AI 稿", translator: "ai" });
    editing.undo();
    expect(chapter.value?.blocks[0].sentences[0].translation).toBeNull();
  });
});
