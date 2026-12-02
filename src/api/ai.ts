import { Channel, invoke } from "@tauri-apps/api/core";

/** 一个已保存的服务（Rust `AiServiceView`）。 */
export interface AiService {
  id: string;
  name: string;
  baseUrl: string;
  model: string;
  noAuth: boolean;
  /** 每次请求最多发送的输入字数。 */
  contextChars: number;
  /** 仅表示 keyring 中是否已有密钥；后端永远不会返回明文。 */
  hasApiKey: boolean;
}

export interface AiServiceInput {
  /** null 表示新建。 */
  id: string | null;
  name: string;
  baseUrl: string;
  model: string;
  noAuth: boolean;
  contextChars: number;
  /** null 表示沿用已保存的密钥；无需鉴权时后端会忽略并清除旧密钥。 */
  apiKey: string | null;
}

export type AiRole = "chat" | "translate" | "organize";
/** 每种用途实际使用的服务 id；没有任何服务时为 null。 */
export type AiRoles = Record<AiRole, string | null>;

export interface AiConnectionTestResult {
  ok: boolean;
  message: string;
  latencyMs: number;
  httpStatus: number | null;
  model: string | null;
}

// 以下与 src-tauri/src/ai/prompt.rs、ai/mod.rs 的 serde 结构一一对齐（手工镜像）。

export interface GlossaryHint {
  term: string;
  reading: string | null;
  gloss: string;
  note: string | null;
}

/** 翻译工程的上下文；system prompt 由 Rust 侧据此生成。 */
export interface ChatContext {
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
  /** 阅读页问答开始时先到：这一轮在本书会话里的 id。 */
  | { kind: "turn"; turnId: number }
  | { kind: "delta"; text: string }
  /** refs：阅读页问答里能跳转的段落标签 n → 块 id。 */
  | { kind: "done"; finishReason: string | null; refs?: Record<string, string> }
  | { kind: "cancelled" }
  | { kind: "error"; message: string };

export const listAiServices = (): Promise<AiService[]> => invoke("list_ai_services");
export const saveAiService = (input: AiServiceInput): Promise<AiService> =>
  invoke("save_ai_service", { input });
export const deleteAiService = (serviceId: string): Promise<void> =>
  invoke("delete_ai_service", { serviceId });
export const testAiService = (input: AiServiceInput): Promise<AiConnectionTestResult> =>
  invoke("test_ai_service", { input });
export const getAiRoles = (): Promise<AiRoles> => invoke("get_ai_roles");
export const saveAiRoles = (roles: AiRoles): Promise<AiRoles> => invoke("save_ai_roles", { roles });

/** 某种用途实际会用的服务；没有配置时返回 null。 */
export async function serviceForRole(role: AiRole): Promise<AiService | null> {
  const [services, roles] = await Promise.all([listAiServices(), getAiRoles()]);
  return services.find((service) => service.id === roles[role]) ?? null;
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

// 阅读页问答，与 src-tauri/src/ai/reading.rs 对齐。上下文、历史与术语都由 Rust 读取。

/** 读者的位置：焦点所在块与句；没有焦点时是滚动位置所在的块。 */
export interface ReadingPosition {
  blockId: string;
  sentenceId: string | null;
}

export type ReadingAsk =
  | { kind: "sentence"; sentenceId: string }
  | {
      kind: "word";
      surface: string;
      lemma: string | null;
      reading: string | null;
      sentenceId: string;
    }
  /** 划选的一段，可以跨句跨段。 */
  | { kind: "passage"; text: string; startSentenceId: string; endSentenceId: string }
  | { kind: "question"; text: string; focusSentenceId: string | null }
  /** 请 AI 改进这一句的译文。 */
  | { kind: "improve"; sentenceId: string };

export interface ReadingChatRequest {
  requestId: string;
  bookId: string;
  chapterFile: string;
  position: ReadingPosition;
  /** 译文框里还没提交的译文。 */
  focusTranslation: string | null;
  ask: ReadingAsk;
}

/** 存档的提问：问什么、在哪里问，以及当时的原文快照。 */
export interface TurnAsk {
  ask: ReadingAsk;
  chapterFile: string;
  position: ReadingPosition;
  focusTranslation: string | null;
  source: string | null;
}

/** 本书会话里的一轮。 */
export interface ReadingTurn {
  id: number;
  chapterId: string;
  ask: TurnAsk;
  answer: string;
  status: "pending" | "done" | "cancelled" | "error";
  refs: Record<string, string>;
  finishReason: string | null;
  error: string | null;
  compressed: boolean;
  createdAt: string;
}

/** Resolves with the id of the turn it saved, or null when it failed before saving one. */
export function streamReadingChat(
  request: ReadingChatRequest,
  onChunk: (chunk: ChatChunk) => void,
): Promise<number | null> {
  const onEvent = new Channel<ChatChunk>(onChunk);
  return invoke<number | null>("stream_reading_chat", { request, onEvent });
}

/** 重试会话里的一轮：复用同一行，按它提问时的章节和位置重新回答。 */
export function retryReadingTurn(
  bookId: string,
  turnId: number,
  requestId: string,
  onChunk: (chunk: ChatChunk) => void,
): Promise<number | null> {
  const onEvent = new Channel<ChatChunk>(onChunk);
  return invoke<number | null>("retry_reading_turn", { bookId, turnId, requestId, onEvent });
}

export const loadAiSession = (bookId: string): Promise<ReadingTurn[]> =>
  invoke("load_ai_session", { bookId });
export const clearAiSession = (bookId: string): Promise<void> =>
  invoke("clear_ai_session", { bookId });

// 一次性任务，与 src-tauri/src/ai/tasks.rs 对齐。模型按「[编号] 内容」逐行作答。

/** 逐句翻译一批还没有译文的句子。 */
export interface DraftTaskRequest {
  kind: "draft";
  requestId: string;
  sourceLang: string;
  targetLang: string;
  title: string | null;
  /** 译者对本书的翻译要求。 */
  brief: string;
  /** 紧接在本批之前的几句，只用于把握语境。 */
  context: { source: string; translation: string | null }[];
  sentences: string[];
  glossary: GlossaryHint[];
}

/** 判断一批短行是标题（heading）、杂质（noise）还是正文（body）。 */
export interface StructureTaskRequest {
  kind: "structure";
  requestId: string;
  sourceLang: string;
  title: string | null;
  lines: { text: string; before: string | null; after: string | null }[];
}

export type AiTaskRequest = DraftTaskRequest | StructureTaskRequest;

/** 发起一次性任务；事件协议与取消方式同 streamAiChat。 */
export function streamAiTask(
  request: AiTaskRequest,
  onChunk: (chunk: ChatChunk) => void,
): Promise<void> {
  const onEvent = new Channel<ChatChunk>(onChunk);
  return invoke<void>("stream_ai_task", { request, onEvent });
}

/** 请求取消；返回该请求在后端是否仍在进行。 */
export function cancelAiChat(requestId: string): Promise<boolean> {
  return invoke<boolean>("cancel_ai_chat", { requestId });
}
