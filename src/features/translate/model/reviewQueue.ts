import type { Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";

export function reviewQueue(chapter: Chapter, editor: EditorState) {
  return chapter.blocks.flatMap((block) =>
    block.sentences
      .filter((sentence) => {
        const state = editor.sentences[sentence.id];
        return Boolean(
          editor.blocks[block.id]?.reviewNeeded ||
          state?.reviewNeeded ||
          state?.translationStale ||
          (sentence.translation?.text.trim() && !state?.translated),
        );
      })
      .map((sentence) => ({ blockId: block.id, sentenceId: sentence.id })),
  );
}
