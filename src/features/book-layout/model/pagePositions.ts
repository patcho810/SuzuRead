import type { BookPage } from "./types";
import type { MeasuredDocument } from "../dom/measureDocument";
import { sentenceText } from "./sentenceText";

/** A content address survives resizing; computed page numbers do not. */
export interface TextLocation {
  blockId: string | null;
  sentenceId: string | null;
  offset: number;
  noteId?: string | null;
  /** Source offsets are sentence-relative; translation offsets are block-relative. */
  textKind?: "source" | "translation";
}

export interface PagePosition extends TextLocation {
  page: number;
  total: number;
}

export type PageTarget = TextLocation | "start" | "end";

export function pagePosition(
  pages: BookPage[],
  index: number,
  layout: MeasuredDocument | null,
): PagePosition {
  const page = pages[index];
  const first =
    page?.units.find((unit) => layout?.content.get(unit.unitId)?.content.kind !== "space") ??
    page?.units[0];
  const item = first && layout?.content.get(first.unitId)?.content;
  const note = page?.notes[0];
  if (!item && note && layout) {
    return {
      blockId: layout.notes.find((entry) => entry.id === note.noteId)?.blockId ?? null,
      sentenceId: null,
      offset:
        layout.measuredNotes.find((entry) => entry.id === note.noteId)?.lines[note.startLine]
          ?.start ?? 0,
      noteId: note.noteId,
      page: index,
      total: pages.length,
    };
  }
  const slice = item?.kind === "source" ? item.slices[0] : null;
  const translationSentence =
    item?.kind === "translation"
      ? (sentenceText(item.block.sentences, "translation").ranges.find(
          (range) => range.start <= (item.offset ?? 0) && range.end > (item.offset ?? 0),
        )?.sentenceId ?? item.sentenceId)
      : null;
  return {
    blockId: item?.block.id ?? null,
    sentenceId:
      slice?.sentence.id ??
      (item?.kind === "translation" ? translationSentence : item?.block.sentences[0]?.id) ??
      null,
    offset: item?.kind === "translation" ? (item.offset ?? 0) : (slice?.start ?? 0),
    ...(item?.kind === "translation" ? { textKind: "translation" as const } : {}),
    page: index,
    total: pages.length,
  };
}

export function pageForTarget(
  pages: BookPage[],
  layout: MeasuredDocument,
  target: PageTarget,
): number {
  if (target === "start") return 0;
  if (target === "end") return Math.max(0, pages.length - 1);
  if (target.textKind === "translation") {
    const index = pages.findIndex((page) =>
      page.units.some((unit) => {
        const item = layout.content.get(unit.unitId)?.content;
        if (item?.kind !== "translation" || item.block.id !== target.blockId) return false;
        const start = item.offset ?? 0;
        return start <= target.offset && start + item.text.length > target.offset;
      }),
    );
    if (index >= 0) return index;
  }
  if (target.noteId) {
    const note = layout.measuredNotes.find((entry) => entry.id === target.noteId);
    const index = pages.findIndex((page) =>
      page.notes.some(
        (part) =>
          part.noteId === target.noteId &&
          note &&
          note.lines[part.startLine].start <= target.offset &&
          note.lines[part.endLine - 1].end > target.offset,
      ),
    );
    if (index >= 0) return index;
  }
  if (target.sentenceId) {
    // Original-only mode still needs a useful corresponding source position.
    const sourceOffset = target.textKind === "translation" ? 0 : target.offset;
    const index = pages.findIndex((page) =>
      page.units.some((unit) => {
        const item = layout.content.get(unit.unitId)?.content;
        if (item?.kind === "source")
          return item.slices.some(
            (slice) =>
              slice.sentence.id === target.sentenceId &&
              slice.start <= sourceOffset &&
              slice.end > sourceOffset,
          );
        return (
          item?.kind === "composition" &&
          item.block.sentences.some((sentence) => sentence.id === target.sentenceId)
        );
      }),
    );
    if (index >= 0) return index;
  }
  const blockIndex = pages.findIndex((page) =>
    page.units.some((unit) => layout.content.get(unit.unitId)?.content.block.id === target.blockId),
  );
  return Math.max(0, blockIndex);
}
