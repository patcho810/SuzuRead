import type { Block, Chapter } from "../../../types/srpkg";
import { emptyEditorState, type EditorState } from "../../../types/editor";
import { applyProposal, parseProposal, type ProposalEdit, type WorkflowKind } from "./proposals";

export interface WorkflowTask {
  id: string;
  blockId: string;
  /** The full block guards against edits made while requests are in flight. */
  expectedBlock: string;
  input: Block;
  status: "pending" | "running" | "ready" | "accepted" | "rejected" | "error";
  edits: ProposalEdit[];
  error: string | null;
}
export interface WorkflowJob {
  version: 1;
  id: string;
  kind: WorkflowKind;
  instructions: string;
  tasks: WorkflowTask[];
}

export function createWorkflow(
  chapter: Chapter,
  editor: EditorState,
  kind: WorkflowKind,
  instructions: string,
  blockId: string | null,
): WorkflowJob {
  if (instructions.length > 2000) throw new Error("编辑要求不能超过 2000 字符。");
  const id = crypto.randomUUID();
  const tasks: WorkflowTask[] = [];
  for (const block of chapter.blocks) {
    if (block.type === "image" || (blockId && block.id !== blockId)) continue;
    const input = structuredClone(block);
    if (kind === "translation") {
      input.sentences = input.sentences.filter(
        (sentence) =>
          sentence.text.trim() &&
          sentence.translation?.translator !== "human" &&
          !editor.sentences[sentence.id]?.translated,
      );
      if (!input.sentences.length) continue;
    }
    const characters = input.sentences.reduce(
      (sum, sentence) => sum + [...sentence.text].length,
      0,
    );
    tasks.push({
      id: `${id}-${tasks.length}`,
      blockId: block.id,
      expectedBlock: JSON.stringify(block),
      input,
      status: characters > 8000 ? "error" : "pending",
      edits: [],
      error: characters > 8000 ? "本段超过 8000 字，请先分段后重新生成任务。" : null,
    });
  }
  return { version: 1, id, kind, instructions, tasks };
}

export function restoredWorkflow(value: unknown): WorkflowJob | null {
  try {
    if (!value || typeof value !== "object") return null;
    const job = structuredClone(value) as WorkflowJob;
    if (
      job.version !== 1 ||
      typeof job.id !== "string" ||
      typeof job.instructions !== "string" ||
      job.instructions.length > 2000 ||
      !Array.isArray(job.tasks) ||
      job.tasks.length > 10000 ||
      !["translation", "structure"].includes(job.kind)
    )
      return null;
    const ids = new Set<string>();
    for (const task of job.tasks) {
      if (
        !task ||
        typeof task.id !== "string" ||
        ids.has(task.id) ||
        typeof task.blockId !== "string" ||
        typeof task.expectedBlock !== "string" ||
        !["pending", "running", "ready", "accepted", "rejected", "error"].includes(task.status) ||
        (task.error !== null && typeof task.error !== "string") ||
        !Array.isArray(task.edits)
      )
        return null;
      ids.add(task.id);
      const original = JSON.parse(task.expectedBlock) as Block;
      if (
        !validInput(original) ||
        !validInput(task.input) ||
        original.id !== task.blockId ||
        task.input.id !== task.blockId ||
        task.input.sentences.some(
          (sentence) =>
            !original.sentences.some(
              (source) => source.id === sentence.id && source.text === sentence.text,
            ),
        )
      )
        return null;
      if (task.status === "ready") {
        // Reuse the same contract as live responses; stored data is not trusted either.
        const wireEdits = task.edits.map((edit) =>
          edit.kind === "ruby"
            ? { kind: edit.kind, sentenceId: edit.sentenceId, ...edit.ruby }
            : edit,
        );
        task.edits = parseProposal(
          JSON.stringify({ edits: wireEdits }),
          task.input,
          job.kind,
          task.id,
        );
        applyProposal(
          { chapter_id: "restored", blocks: [original] },
          emptyEditorState(),
          task.blockId,
          task.expectedBlock,
          task.edits,
        );
      } else task.edits = [];
      if (task.status === "running") {
        task.status = "pending";
        task.error = "上次处理已中断，可继续。";
      }
    }
    return job;
  } catch {
    return null;
  }
}

function validInput(block: Block): boolean {
  return (
    !!block &&
    typeof block.id === "string" &&
    ["paragraph", "heading", "note"].includes(block.type) &&
    Array.isArray(block.notes) &&
    Array.isArray(block.sentences) &&
    block.sentences.length > 0 &&
    block.sentences.every(
      (sentence) =>
        !!sentence &&
        typeof sentence.id === "string" &&
        typeof sentence.text === "string" &&
        Array.isArray(sentence.tokens) &&
        (sentence.ruby == null || Array.isArray(sentence.ruby)),
    ) &&
    new Set(block.sentences.map((sentence) => sentence.id)).size === block.sentences.length
  );
}
