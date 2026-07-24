import type { BlockType, Chapter, Sentence } from "../../../types/srpkg";

export interface TranslationRow {
  blockId: string;
  blockType: BlockType;
  sentence: Sentence;
  source: string;
  target: string;
}

export function buildTranslationRows(chapter: Chapter): TranslationRow[] {
  return chapter.blocks.flatMap((block) =>
    block.sentences.map((sentence) => ({
      blockId: block.id,
      blockType: block.type,
      sentence,
      source: sentence.text,
      target: sentence.translation?.text ?? "",
    })),
  );
}
