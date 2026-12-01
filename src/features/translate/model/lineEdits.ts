// 以「源行」为单位的结构整理：删除一行、改写一行、把一行提成独立的标题段。
// 一次调用处理任意多行，只复制一次章节——整理几百行（如清理 Markdown 记号）也是一步。
import { toRaw } from "vue";
import type { Block, BlockType, Chapter, Sentence } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { defaultBlockLayout } from "../../../types/layout";
import { sourceLines } from "../../book-layout/model/sourceLines";
import { inlineAfterTextChange, joinInline, setInline } from "../../book-layout/model/inlineMarks";
import type { EditResult } from "./chapterEdits";

/** One line of the original text: the sentences shown together on that line. */
export interface ChapterLine {
  /** Id of the line's first sentence; identifies the line. */
  id: string;
  blockId: string;
  blockType: BlockType;
  /** The line is the only one in its block. */
  alone: boolean;
  text: string;
  /** Carries notes or authored readings; bulk clean-up leaves such lines to the translator. */
  annotated: boolean;
}

export type LineAction =
  | { kind: "delete" }
  /** Replace the line's text (e.g. with Markdown marks removed). */
  | { kind: "text"; text: string }
  /** Make the line a heading block of its own, optionally with new text. */
  | { kind: "heading"; level: number | null; text?: string };

export function chapterLines(chapter: Chapter): ChapterLine[] {
  return chapter.blocks.flatMap((block) => {
    const noted = new Set(
      block.notes.flatMap((note) => [
        ...(note.ranges ?? []).map((range) => range.sentence_id),
        ...(note.anchor ? [note.anchor] : []),
      ]),
    );
    const lines = sourceLines(block.sentences);
    return lines.map((line) => ({
      id: line[0].id,
      blockId: block.id,
      blockType: block.type,
      alone: lines.length === 1,
      text: line.map((sentence) => sentence.text).join(""),
      annotated: line.some((sentence) => sentence.ruby?.length || noted.has(sentence.id)),
    }));
  });
}

/**
 * Apply actions keyed by line id. Lines given here must not be `annotated`
 * (the scans that propose actions skip those).
 */
export function applyLineActions(
  chapter: Chapter,
  editor: EditorState,
  actions: ReadonlyMap<string, LineAction>,
): EditResult {
  const next = {
    chapter: structuredClone(toRaw(chapter)),
    editor: structuredClone(toRaw(editor)),
  };
  const deleted = new Set(next.editor.deletedIds);
  const drop = (id: string) => {
    deleted.add(id);
    delete next.editor.sentences[id];
  };

  // Fresh block ids continue after the highest `{chapter}-bNNN` ever used.
  const prefix = `${next.chapter.chapter_id}-b`;
  let lastNumber = 0;
  for (const id of [...next.chapter.blocks.map((block) => block.id), ...deleted]) {
    const number = id.startsWith(prefix) ? Number(id.slice(prefix.length)) : Number.NaN;
    if (Number.isInteger(number)) lastNumber = Math.max(lastNumber, number);
  }
  const newBlockId = () => `${prefix}${String(++lastNumber).padStart(3, "0")}`;

  /** Collapse a line into its first sentence with new text. */
  function retext(line: Sentence[], text: string): Sentence {
    const [first, ...rest] = line;
    const translated = line.find((sentence) => sentence.translation?.text);
    first.translation = translated
      ? {
          text: line.map((sentence) => sentence.translation?.text ?? "").join(""),
          translator: translated.translation!.translator,
        }
      : null;
    // Marks and inline images of the whole line follow the rewrite (e.g. Markdown marks removed).
    const joined = joinInline(line);
    const inline = inlineAfterTextChange(
      joined.marks,
      joined.images,
      line.map((sentence) => sentence.text).join(""),
      text,
    );
    setInline(first, inline.marks, inline.images);
    first.text = text;
    first.tokens = [];
    next.editor.sentences[first.id] = { textModified: true, tokensStale: true };
    rest.forEach((sentence) => drop(sentence.id));
    return first;
  }

  const blocks: Block[] = [];
  for (const block of next.chapter.blocks) {
    const lines = sourceLines(block.sentences);
    if (!lines.some((line) => actions.has(line[0].id))) {
      blocks.push(block);
      continue;
    }
    // Runs of lines that stay in one block; a heading line is always a run of its own.
    const pieces: { sentences: Sentence[]; heading: { level: number | null } | null }[] = [];
    for (const line of lines) {
      const action = actions.get(line[0].id);
      if (action?.kind === "delete") {
        line.forEach((sentence) => drop(sentence.id));
        continue;
      }
      const sentences =
        action && action.text !== undefined && action.text !== line.map((s) => s.text).join("")
          ? [retext(line, action.text)]
          : line;
      const last = pieces[pieces.length - 1];
      if (action?.kind === "heading") pieces.push({ sentences, heading: action });
      else if (last && !last.heading) last.sentences.push(...sentences);
      else pieces.push({ sentences, heading: null });
    }
    if (!pieces.length) {
      drop(block.id);
      continue;
    }
    pieces.forEach((piece, index) => {
      const first = index === 0;
      const last = index === pieces.length - 1;
      const ids = new Set(piece.sentences.map((sentence) => sentence.id));
      let layout = block.layout
        ? {
            ...block.layout,
            page_break_before: first && block.layout.page_break_before,
            page_break_after: last && block.layout.page_break_after,
          }
        : null;
      if (piece.heading && (layout || piece.heading.level !== null))
        layout = { ...(layout ?? defaultBlockLayout()), heading_level: piece.heading.level };
      blocks.push({
        ...block,
        id: first ? block.id : newBlockId(),
        type: piece.heading ? "heading" : block.type,
        sentences: piece.sentences,
        // A note follows the sentence it is attached to; unattached ones stay with the first piece.
        notes: block.notes.filter((note) => {
          const owner = note.ranges?.[0]?.sentence_id ?? note.anchor;
          return owner && pieces.some((p) => p.sentences.some((s) => s.id === owner))
            ? ids.has(owner)
            : first;
        }),
        gap_before: first ? block.gap_before : 0,
        source_spacing: block.source_spacing
          ? {
              before: first ? block.source_spacing.before : "\n",
              after: last ? block.source_spacing.after : "",
            }
          : block.source_spacing,
        layout,
      });
    });
  }
  next.chapter.blocks = blocks;
  next.editor.deletedIds = [...deleted];
  return next;
}
