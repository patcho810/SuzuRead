import { Channel, invoke } from "@tauri-apps/api/core";
import type { Block } from "../types/srpkg";
import type { ChatChunk, GlossaryHint } from "./ai";
import type { WorkflowKind } from "../features/workflows/model/proposals";
import type { WorkflowJob } from "../features/workflows/model/jobs";

export interface WorkflowRequest {
  requestId: string;
  kind: WorkflowKind;
  instructions: string;
  sourceLang: string;
  targetLang: string;
  block: Block;
  glossary: GlossaryHint[];
}
export const streamWorkflow = (request: WorkflowRequest, onChunk: (chunk: ChatChunk) => void) =>
  invoke<void>("stream_ai_workflow", { request, onEvent: new Channel<ChatChunk>(onChunk) });
export const loadWorkflow = (projectId: string, chapterFile: string) =>
  invoke<unknown>("load_ai_workflow", { projectId, chapterFile });
export const saveWorkflow = (projectId: string, chapterFile: string, payload: WorkflowJob) =>
  invoke<void>("save_ai_workflow", { projectId, chapterFile, payload });
