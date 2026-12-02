// AI 对话请求的纯函数：从章节取句子上下文、把界面消息整理成历史、生成展示文案与请求 ID。
// 不依赖 Vue，便于单测；会话状态机在 composables/useAssistantConversation.ts。
import type { ChatAsk, ChatTurn, SentenceRef } from "../../../api/ai";
import type { Block, Sentence } from "../../../types/srpkg";

/** 界面里一条回答的状态。 */
export type AssistantStatus = "pending" | "streaming" | "done" | "cancelled" | "error";

export interface UserMessage<A = ChatAsk> {
  id: number;
  role: "user";
  /** 气泡主文案。 */
  text: string;
  /** 随提问附带的原文句子，气泡里以小字引用。 */
  quote: string | null;
  /** 结构化提问，重试与历史复用。 */
  ask: A;
}

export interface AssistantMessage {
  id: number;
  role: "assistant";
  text: string;
  status: AssistantStatus;
  error: string | null;
  finishReason: string | null;
  /** 阅读页：这一轮在本书会话里的 id（重试复用同一行）。 */
  turnId?: number;
  /** 阅读页：回答里能跳转的段落标签 n → 块 id，与提问时的章节对应。 */
  refs?: Record<string, string>;
  /** 阅读页：提问时所在的章节。 */
  chapterFile?: string;
  /** 阅读页：已整理进记忆的一轮，按章折叠显示。 */
  compressed?: boolean;
  /** 阅读页：回答第一行给出的【译文】，以及它属于哪一句；可以拿去与当前译文对比。 */
  suggestion?: { sentenceId: string; text: string };
}

export type ChatMessage<A = ChatAsk> = UserMessage<A> | AssistantMessage;

/** 送给模型的历史最多保留的问答对数（Rust 侧还会按字数再裁一次）。 */
export const HISTORY_PAIRS = 6;

/** 把一句转成请求里的 SentenceRef，并带上章内相邻句（可跨块）。 */
export function toSentenceRef(blocks: Block[], sentence: Sentence): SentenceRef {
  const ordered = blocks.flatMap((block) => block.sentences);
  const index = ordered.findIndex((item) => item.id === sentence.id);
  return {
    text: sentence.text,
    translation: nonBlank(sentence.translation?.text),
    before: index > 0 ? nonBlank(ordered[index - 1].text) : null,
    after: index >= 0 && index < ordered.length - 1 ? nonBlank(ordered[index + 1].text) : null,
  };
}

/**
 * 从界面消息整理出送给模型的历史：只取「提问 → 已完成或已停止且有正文的回答」的完整对，
 * 失败、等待中的回答连同其提问一起跳过，保证问答严格交替。
 */
export function buildHistory(messages: ChatMessage[], maxPairs = HISTORY_PAIRS): ChatTurn[] {
  const pairs: ChatTurn[][] = [];
  for (let index = 0; index + 1 < messages.length; index += 1) {
    const question = messages[index];
    const answer = messages[index + 1];
    if (question.role !== "user" || answer.role !== "assistant") continue;
    if (answer.status !== "done" && answer.status !== "cancelled") continue;
    if (!answer.text.trim()) continue;
    pairs.push([
      { role: "user", ask: question.ask },
      { role: "assistant", text: answer.text },
    ]);
  }
  return pairs.slice(-maxPairs).flat();
}

/** 用户气泡的展示文案：主文案 + 引用的原文句。 */
export function describeAsk(ask: ChatAsk): { text: string; quote: string | null } {
  switch (ask.kind) {
    case "sentence":
      return { text: "给出翻译建议", quote: ask.sentence.text };
    case "word":
      return { text: `「${ask.surface}」在这里是什么意思？`, quote: ask.sentence.text };
    case "question":
      return { text: ask.text, quote: ask.focus?.text ?? null };
  }
}

/** 从回答里摘一行短摘要（查询记录用）：取首个非空行、去掉 Markdown 标记后截断。 */
export function summarizeAnswer(text: string, maxChars = 60): string {
  const line =
    text
      .split("\n")
      .map((item) =>
        item
          .replace(/^\s*(?:#{1,6}\s+|[-*+]\s+|\d+[.)]\s+|>\s*)/, "")
          .replace(/[*_`]/g, "")
          .trim(),
      )
      .find((item) => item.length > 0) ?? "";
  const chars = Array.from(line);
  return chars.length > maxChars ? `${chars.slice(0, maxChars).join("")}…` : line;
}

let requestCounter = 0;

/** 生成请求 ID：时间 + 计数 + 随机串，满足后端的 [A-Za-z0-9_-]{1,64}。 */
export function newRequestId(): string {
  requestCounter += 1;
  const random = Math.random().toString(36).slice(2, 8);
  return `chat-${Date.now().toString(36)}-${requestCounter.toString(36)}-${random}`;
}

function nonBlank(value: string | null | undefined): string | null {
  return value && value.trim() ? value : null;
}
