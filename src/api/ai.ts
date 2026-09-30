import { Channel, invoke } from "@tauri-apps/api/core";

export interface AiSettings {
  baseUrl: string;
  model: string;
  noAuth: boolean;
  /** 仅表示 keyring 中是否已有密钥；后端永远不会返回明文。 */
  hasApiKey: boolean;
}

export interface AiSettingsInput {
  baseUrl: string;
  model: string;
  noAuth: boolean;
  /** null 表示沿用已保存的密钥；无需鉴权时后端会忽略并清除旧密钥。 */
  apiKey: string | null;
}

export interface AiConnectionTestResult {
  ok: boolean;
  message: string;
  latencyMs: number;
  httpStatus: number | null;
  model: string | null;
}

// 以下与 src-tauri/src/ai/prompt.rs、ai/mod.rs 的 serde 结构一一对齐（手工镜像）。

export type ChatMode = "reading" | "translating";

export interface GlossaryHint {
  term: string;
  reading: string | null;
  gloss: string;
  note: string | null;
}

/** 书籍 / 工程的上下文；system prompt 由 Rust 侧据此生成。 */
export interface ChatContext {
  mode: ChatMode;
  title: string | null;
  sourceLang: string;
  targetLang: string;
  chapterTitle: string | null;
  glossary: GlossaryHint[];
}

/** 一句原文及其上下文。translation 在阅读页是包内精译，在翻译工程是当前译文。 */
export interface SentenceRef {
  text: string;
  translation: string | null;
  before: string | null;
  after: string | null;
}

export type ChatAsk =
  | { kind: "sentence"; sentence: SentenceRef }
  | {
      kind: "word";
      surface: string;
      lemma: string | null;
      reading: string | null;
      sentence: SentenceRef;
    }
  | { kind: "question"; text: string; focus: SentenceRef | null };

export type ChatTurn = { role: "user"; ask: ChatAsk } | { role: "assistant"; text: string };

export interface AiChatRequest {
  /** 前端生成，仅含 [A-Za-z0-9_-]，用于取消。 */
  requestId: string;
  context: ChatContext;
  history: ChatTurn[];
  ask: ChatAsk;
}

/** 流式事件。每个请求以恰好一个 done / cancelled / error 结束。 */
export type ChatChunk =
  | { kind: "delta"; text: string }
  | { kind: "done"; finishReason: string | null }
  | { kind: "cancelled" }
  | { kind: "error"; message: string };

export function getAiSettings(): Promise<AiSettings> {
  return invoke<AiSettings>("get_ai_settings");
}

export function saveAiSettings(input: AiSettingsInput): Promise<AiSettings> {
  return invoke<AiSettings>("save_ai_settings", { input });
}

export function testAiConnection(input: AiSettingsInput): Promise<AiConnectionTestResult> {
  return invoke<AiConnectionTestResult>("test_ai_connection", { input });
}

/**
 * 发起流式对话。事件经 Channel 按序推给 onChunk；返回的 Promise 在回答结束后 resolve，
 * 失败也以 error 事件送达（只有参数无法解析等调用层错误才会 reject）。
 */
export function streamAiChat(
  request: AiChatRequest,
  onChunk: (chunk: ChatChunk) => void,
): Promise<void> {
  const onEvent = new Channel<ChatChunk>(onChunk);
  return invoke<void>("stream_ai_chat", { request, onEvent });
}

/** 请求取消；返回该请求在后端是否仍在进行。 */
export function cancelAiChat(requestId: string): Promise<boolean> {
  return invoke<boolean>("cancel_ai_chat", { requestId });
}
