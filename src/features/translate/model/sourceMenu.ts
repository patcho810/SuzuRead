import type { DropdownOption } from "naive-ui";
import type { TextRange } from "../../../types/layout";
import { isTextBlockType, type Block, type Chapter } from "../../../types/srpkg";
import type { ContentEdit } from "./contentEdits";

/** Where the user right-clicked in the source column. */
export interface SourceTarget {
  blockId: string;
  sentenceId: string;
  /** Caret offset in the sentence (UTF-16), or null when it could not be determined. */
  offset: number | null;
  /** A non-empty text selection in the source column, if any. */
  ranges: TextRange[];
}

export interface AnnotationDraft {
  kind: "note" | "ruby";
  id: string;
  ranges: TextRange[];
  text: string;
  style?: "above" | "parentheses";
}

export type MenuAction =
  { edit: ContentEdit } | { dialog: "text" | "format" } | { annotation: AnnotationDraft };

interface Located {
  block: Block;
  blockIndex: number;
  sentenceIndex: number;
}

function locate(chapter: Chapter, target: SourceTarget): Located | null {
  const blockIndex = chapter.blocks.findIndex((block) => block.id === target.blockId);
  const block = chapter.blocks[blockIndex];
  const sentenceIndex = block?.sentences.findIndex((s) => s.id === target.sentenceId) ?? -1;
  return block && sentenceIndex >= 0 ? { block, blockIndex, sentenceIndex } : null;
}

const covers = (range: { start: number; end: number }, offset: number | null) =>
  offset !== null && range.start <= offset && offset < range.end;

/** The next free `prefix-N` among existing note and ruby ids in the chapter. */
export function nextAnnotationId(chapter: Chapter, prefix: "note" | "ruby"): string {
  let max = 0;
  for (const block of chapter.blocks) {
    const ids = [
      ...block.notes.map((note) => note.id ?? ""),
      ...block.sentences.flatMap((sentence) => (sentence.ruby ?? []).map((ruby) => ruby.id)),
    ];
    for (const id of ids) {
      const match = id.match(new RegExp(`^${prefix}-(\\d+)$`));
      if (match) max = Math.max(max, Number(match[1]));
    }
  }
  return `${prefix}-${max + 1}`;
}

/** A separator has no sentences; its target carries only the block id. */
function separatorAt(chapter: Chapter, target: SourceTarget): Block | null {
  const block = chapter.blocks.find((item) => item.id === target.blockId);
  return block?.type === "separator" ? block : null;
}

export function buildSourceMenu(chapter: Chapter, target: SourceTarget): DropdownOption[] {
  if (separatorAt(chapter, target))
    return [
      {
        type: "group",
        key: "g-separator",
        label: "分隔线",
        children: [{ key: "delete-block", label: "删除分隔线" }],
      },
    ];
  const found = locate(chapter, target);
  if (!found) return [];
  const { block, blockIndex, sentenceIndex } = found;
  const sentence = block.sentences[sentenceIndex];
  const groups: DropdownOption[] = [];

  if (target.ranges.length) {
    const sameBlock = target.ranges.every((range) =>
      block.sentences.some((s) => s.id === range.sentence_id),
    );
    groups.push({
      type: "group",
      key: "g-selection",
      label: "选中文字",
      children: [
        {
          key: "add-note",
          label: sameBlock ? "添加注释…" : "注释需在同一段内",
          disabled: !sameBlock,
        },
        {
          key: "add-ruby",
          label: target.ranges.length === 1 ? "添加特殊注音…" : "注音只能在一句之内",
          disabled: target.ranges.length !== 1,
        },
        { key: "heading-selection", label: "设为标题", disabled: !sameBlock },
      ],
    });
  }

  const annotations: DropdownOption[] = [];
  for (const ruby of sentence.ruby ?? []) {
    if (!covers(ruby, target.offset)) continue;
    annotations.push(
      { key: `edit-ruby:${ruby.id}`, label: `编辑注音「${ruby.text}」…` },
      { key: `remove-ruby:${ruby.id}`, label: "移除注音" },
    );
  }
  block.notes.forEach((note, index) => {
    const id = note.id ?? `${block.id}-legacy-note-${index}`;
    const hit = note.ranges?.some((r) => r.sentence_id === sentence.id && covers(r, target.offset));
    if (hit)
      annotations.push(
        { key: `edit-note:${id}`, label: `编辑注释「${note.text.slice(0, 12)}」…` },
        { key: `remove-note:${id}`, label: "移除注释" },
      );
  });
  if (annotations.length)
    groups.push({
      type: "group",
      key: "g-annotations",
      label: "注释与注音",
      children: annotations,
    });

  const offset = target.offset;
  const next = block.sentences[sentenceIndex + 1];
  groups.push({
    type: "group",
    key: "g-sentence",
    label: "句子",
    children: [
      { key: "edit-text", label: "编辑原文…" },
      {
        key: "split-sentence",
        label: "在此处分句",
        disabled: offset === null || offset <= 0 || offset >= sentence.text.length,
      },
      ...(next ? [{ key: "merge-next", label: "与下一句合并" }] : []),
      ...(sentenceIndex > 0
        ? [{ key: "toggle-line", label: sentence.line_start ? "与上一句同行" : "在此句前换行" }]
        : []),
      { key: "insert-sentence", label: "在后面插入空句" },
      { key: "delete-sentence", label: "删除本句" },
    ],
  });

  const previous = chapter.blocks[blockIndex - 1];
  groups.push({
    type: "group",
    key: "g-block",
    label: "段落",
    children: [
      ...(sentenceIndex > 0 ? [{ key: "split-block", label: "从本句起另起一段" }] : []),
      ...(previous && isTextBlockType(previous.type)
        ? [{ key: "merge-prev-block", label: "与上一段合并" }]
        : []),
      { key: "insert-block", label: "在后面插入段落" },
      {
        key: "toggle-heading",
        label: block.type === "heading" ? "设为正文" : "设为标题",
      },
      { key: "format", label: "段落格式…" },
      { key: "delete-block", label: "删除本段" },
    ],
  });
  return groups;
}

/** Translate a chosen menu key into an edit or a dialog to open. */
export function menuAction(chapter: Chapter, target: SourceTarget, key: string): MenuAction | null {
  const separator = separatorAt(chapter, target);
  if (separator)
    return key === "delete-block"
      ? { edit: { kind: "delete-block", blockId: separator.id } }
      : null;
  const found = locate(chapter, target);
  if (!found) return null;
  const { block, blockIndex, sentenceIndex } = found;
  const sentence = block.sentences[sentenceIndex];
  const blockId = block.id;
  const sentenceId = sentence.id;
  const [kind, id] = key.split(":");

  switch (kind) {
    case "add-note":
      return {
        annotation: {
          kind: "note",
          id: nextAnnotationId(chapter, "note"),
          ranges: target.ranges,
          text: "",
        },
      };
    case "add-ruby":
      return {
        annotation: {
          kind: "ruby",
          id: nextAnnotationId(chapter, "ruby"),
          ranges: target.ranges,
          text: "",
        },
      };
    case "heading-selection":
      return { edit: { kind: "heading-selection", blockId, ranges: target.ranges } };
    case "edit-ruby": {
      const ruby = sentence.ruby?.find((item) => item.id === id);
      return ruby
        ? {
            annotation: {
              kind: "ruby",
              id: ruby.id,
              ranges: [{ sentence_id: sentenceId, start: ruby.start, end: ruby.end }],
              text: ruby.text,
              style: ruby.style,
            },
          }
        : null;
    }
    case "remove-ruby":
      return { edit: { kind: "remove-ruby", blockId, sentenceId, id } };
    case "edit-note": {
      const index = block.notes.findIndex(
        (note, i) => (note.id ?? `${blockId}-legacy-note-${i}`) === id,
      );
      const note = block.notes[index];
      return note
        ? { annotation: { kind: "note", id, ranges: note.ranges ?? [], text: note.text } }
        : null;
    }
    case "remove-note":
      return { edit: { kind: "remove-note", blockId, id } };
    case "edit-text":
      return { dialog: "text" };
    case "format":
      return { dialog: "format" };
    case "split-sentence":
      return target.offset === null
        ? null
        : { edit: { kind: "split-sentence", blockId, sentenceId, offset: target.offset } };
    case "merge-next": {
      const next = block.sentences[sentenceIndex + 1];
      return next
        ? { edit: { kind: "merge-sentences", blockId, firstId: sentenceId, secondId: next.id } }
        : null;
    }
    case "toggle-line":
      return { edit: { kind: "line-start", blockId, sentenceId, value: !sentence.line_start } };
    case "insert-sentence":
      return { edit: { kind: "insert-sentence", blockId, afterId: sentenceId } };
    case "delete-sentence":
      return { edit: { kind: "delete-sentence", blockId, sentenceId } };
    case "split-block":
      return { edit: { kind: "split-block", blockId, sentenceId } };
    case "merge-prev-block": {
      const previous = chapter.blocks[blockIndex - 1];
      return previous
        ? { edit: { kind: "merge-blocks", firstId: previous.id, secondId: blockId } }
        : null;
    }
    case "insert-block":
      return { edit: { kind: "insert-block", afterId: blockId } };
    case "toggle-heading":
      return {
        edit: {
          kind: "block-type",
          blockId,
          type: block.type === "heading" ? "paragraph" : "heading",
        },
      };
    case "delete-block":
      return { edit: { kind: "delete-block", blockId } };
  }
  return null;
}
