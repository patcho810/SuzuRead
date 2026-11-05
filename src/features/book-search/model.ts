import type { Chapter, ChapterMeta } from "../../types/srpkg";
import { numberedNotes } from "../book-layout/model/annotations";
import type { TextLocation } from "../book-layout/model/pagePositions";
import { sentenceText, type SentenceTextRange } from "../book-layout/model/sentenceText";

export interface BookSearchMatch extends TextLocation {
  chapterFile: string;
  chapterId: string;
  chapterTitle: string;
  kind: "原文" | "译文" | "注释";
  excerpt: string;
}

/** RegExp indices stay in the original UTF-16 string, including case-folding searches. */
export function searchChapter(
  chapter: Chapter,
  meta: ChapterMeta,
  query: string,
  limit = 300,
): BookSearchMatch[] {
  if (!query.trim()) return [];
  const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  const matches: BookSearchMatch[] = [];
  function collect(
    text: string,
    location: TextLocation,
    kind: BookSearchMatch["kind"],
    ranges?: SentenceTextRange[],
  ) {
    for (const match of text.matchAll(pattern)) {
      if (matches.length >= limit) break;
      const index = match.index;
      const range =
        ranges?.find((range) => range.start <= index && range.end > index) ??
        ranges?.find((range) => range.start >= index);
      matches.push({
        ...location,
        sentenceId: range?.sentenceId ?? location.sentenceId,
        offset: kind === "原文" && range ? Math.max(0, index - range.start) : index,
        ...(kind === "译文" ? { textKind: "translation" as const } : {}),
        chapterFile: meta.file,
        chapterId: chapter.chapter_id,
        chapterTitle: meta.title,
        kind,
        excerpt: `${index > 30 ? "…" : ""}${text.slice(Math.max(0, index - 30), index + query.length + 60)}${index + query.length + 60 < text.length ? "…" : ""}`,
      });
    }
  }
  for (const block of chapter.blocks) {
    const location = { blockId: block.id, sentenceId: null, offset: 0 };
    const source = sentenceText(block.sentences, "source");
    const translation = sentenceText(block.sentences, "translation");
    collect(source.text, location, "原文", source.ranges);
    collect(translation.text, location, "译文", translation.ranges);
    if (block.type === "image" && block.translation)
      collect(block.translation.text, location, "译文");
  }
  for (const note of numberedNotes(chapter.blocks))
    collect(
      note.text,
      { blockId: note.blockId, sentenceId: null, offset: 0, noteId: note.id },
      "注释",
    );
  return matches;
}
