import type { Block, Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import type { BlockLayout, RubyAnnotation, TextRange } from "../../../types/layout";
import type { ContentEdit } from "../../translate/model/contentEdits";
import { applyContentEdit } from "../../translate/model/contentEdits";
import { injectTranslation, type EditResult } from "../../translate/model/chapterEdits";

export type WorkflowKind = "translation" | "structure";
export type ProposalEdit =
  | Extract<ContentEdit, { kind: "text" | "block-type" | "layout" | "note" | "ruby" }>
  | { kind: "translation"; blockId: string; sentenceId: string; text: string };

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error("AI 返回的数据格式不正确。");
  return value as Record<string, unknown>;
}
function string(value: unknown, limit = 20000): string {
  if (typeof value !== "string" || value.length > limit)
    throw new Error("AI 返回的文字格式不正确或超出长度限制。");
  return value;
}
function number(value: unknown): number {
  if (typeof value !== "number" || !Number.isFinite(value))
    throw new Error("AI 返回的坐标不是有效数字。");
  return value;
}
function boolean(value: unknown): boolean {
  if (typeof value !== "boolean") throw new Error("AI 返回的分页标记格式不正确。");
  return value;
}
function choice<T extends string>(value: unknown, options: readonly T[]): T {
  if (!options.includes(value as T)) throw new Error("AI 返回了不支持的排版选项。");
  return value as T;
}
function ranges(value: unknown): TextRange[] {
  if (!Array.isArray(value) || value.length > 1000)
    throw new Error("AI 返回的注释范围格式不正确。");
  return value.map((value) => {
    const item = object(value);
    return {
      sentence_id: string(item.sentence_id, 200),
      start: number(item.start),
      end: number(item.end),
    };
  });
}
function layout(value: unknown): BlockLayout {
  const item = object(value);
  if (!Array.isArray(item.lines) || item.lines.length > 1000)
    throw new Error("AI 返回的逐行位置格式不正确。");
  return {
    mode: choice(item.mode, ["flow", "composed"]),
    page_break_before: boolean(item.page_break_before),
    page_break_after: boolean(item.page_break_after),
    align: choice(item.align, ["start", "center", "end"]),
    vertical_position: number(item.vertical_position),
    heading_level: item.heading_level === null ? null : number(item.heading_level),
    lines: item.lines.map((value) => {
      const line = object(value);
      return {
        sentence_id: string(line.sentence_id, 200),
        row: number(line.row),
        inset_em: number(line.inset_em),
      };
    }),
  };
}

/** Treat model output as untrusted data. Bind every operation to the submitted block. */
export function parseProposal(
  answer: string,
  block: Block,
  kind: WorkflowKind,
  idPrefix: string,
): ProposalEdit[] {
  const cleaned = answer
    .trim()
    .replace(/^```(?:json)?\s*/i, "")
    .replace(/\s*```$/, "");
  const result = object(JSON.parse(cleaned));
  if (!Array.isArray(result.edits) || result.edits.length > 1000)
    throw new Error("AI 未返回有效的修改列表。");
  const blockId = block.id;
  return result.edits.map((value, index) => {
    const item = object(value);
    if (kind === "translation" && item.kind !== "translation")
      throw new Error("翻译任务不能修改原文或排版。");
    const sentenceId = typeof item.sentenceId === "string" ? item.sentenceId : "";
    if (
      ["translation", "text", "ruby"].includes(String(item.kind)) &&
      !block.sentences.some((sentence) => sentence.id === sentenceId)
    )
      throw new Error("AI 引用了未提交的句子。");
    switch (item.kind) {
      case "translation":
      case "text":
        return { kind: item.kind, blockId, sentenceId, text: string(item.text) };
      case "block-type":
        return {
          kind: "block-type",
          blockId,
          type: choice(item.type, ["paragraph", "heading", "note"]),
        };
      case "layout":
        return { kind: "layout", blockId, layout: layout(item.layout) };
      case "note":
        return {
          kind: "note",
          blockId,
          id: `${idPrefix}-${index}`,
          text: string(item.text),
          ranges: ranges(item.ranges),
        };
      case "ruby": {
        const ruby: RubyAnnotation = {
          id: `${idPrefix}-${index}`,
          start: number(item.start),
          end: number(item.end),
          text: string(item.text, 2000),
          style: choice(item.style, ["above", "parentheses"]),
        };
        return { kind: "ruby", blockId, sentenceId, ruby };
      }
      default:
        throw new Error("AI 返回了不支持的编辑操作。");
    }
  });
}

export function applyProposal(
  chapter: Chapter,
  editor: EditorState,
  blockId: string,
  expectedBlock: string,
  edits: ProposalEdit[],
): EditResult {
  const block = chapter.blocks.find((item) => item.id === blockId);
  if (!block || JSON.stringify(block) !== expectedBlock)
    throw new Error("此段内容已变化，已阻止覆盖人工修改。请重新生成提案。");
  let result = { chapter, editor };
  for (const edit of edits) {
    if (edit.blockId !== blockId) throw new Error("提案不能修改其他段落。");
    if (edit.kind === "translation") {
      const sentence = block.sentences.find((item) => item.id === edit.sentenceId);
      if (
        sentence?.translation?.translator === "human" ||
        editor.sentences[edit.sentenceId]?.translated
      ) {
        throw new Error("已有人工译文或已确认译文受到保护，请手动修改。");
      }
      result = injectTranslation(
        result.chapter,
        result.editor,
        blockId,
        edit.sentenceId,
        edit.text,
        "ai",
      );
    } else result = applyContentEdit(result.chapter, result.editor, edit);
  }
  return result;
}

export function proposalSummary(edit: ProposalEdit): string {
  switch (edit.kind) {
    case "translation":
      return `译文：${edit.text}`;
    case "text":
      return `原文：${edit.text}`;
    case "block-type":
      return `段落类型：${{ paragraph: "正文", heading: "标题", note: "补充段落" }[edit.type]}`;
    case "layout":
      return `排版：${edit.layout?.mode === "composed" ? "保留逐行构图" : "自动换行"}，${edit.layout?.page_break_before ? "段前分页" : "段前连续"}，${edit.layout?.page_break_after ? "段后分页" : "段后连续"}`;
    case "note":
      return `注释：${edit.text}`;
    case "ruby":
      return `特殊注音：${edit.ruby.text}`;
  }
}
