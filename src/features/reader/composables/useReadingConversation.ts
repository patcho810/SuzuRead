// 阅读页的 AI 对话：每本书一份存档的会话。提问只提交「书 + 章 + 位置 + 问什么」，
// 正文、术语、历史都由 Rust 读取；一问一答对应会话里的一行，重试复用同一行。
import { computed, ref } from "vue";
import {
  cancelAiChat,
  clearAiSession,
  loadAiSession,
  retryReadingTurn,
  serviceForRole,
  streamReadingChat,
  type ChatChunk,
  type ReadingAsk,
  type ReadingChatRequest,
  type ReadingPosition,
  type ReadingTurn,
} from "../../../api/ai";
import type { AssistantMessage, ChatMessage } from "../../assistant/model/chatRequest";
import { newRequestId } from "../../assistant/model/chatRequest";
import { useChatStream, type ChatStreamApi } from "../../assistant/composables/useChatStream";
import { MAX_QUESTION_CHARS } from "../../assistant/composables/useAssistantConversation";
import { extractSuggestion } from "../model/suggestion";

export interface ReadingConversationApi extends ChatStreamApi {
  load(bookId: string): Promise<ReadingTurn[]>;
  /** Both resolve with the id of the turn they saved (null: failed before saving one). */
  stream(request: ReadingChatRequest, onChunk: (chunk: ChatChunk) => void): Promise<number | null>;
  retry(
    bookId: string,
    turnId: number,
    requestId: string,
    onChunk: (chunk: ChatChunk) => void,
  ): Promise<number | null>;
  clear(bookId: string): Promise<void>;
}

/** 读者此刻所在：章、位置，以及译文框里还没提交的那一句译文。 */
export interface ReadingPlace {
  chapterFile: string;
  position: ReadingPosition;
  focusTranslation: string | null;
}

export interface ReadingConversationOptions {
  bookId: () => string;
  /** 章节还在加载时返回 null（此时不能提问）。 */
  place: () => ReadingPlace | null;
  /** 一个回答正常完成时（包括重试）。 */
  onAnswered?: (question: ReadingAsk, reply: AssistantMessage) => void;
  api?: ReadingConversationApi;
}

const defaultApi: ReadingConversationApi = {
  getSettings: () => serviceForRole("chat"),
  cancel: cancelAiChat,
  load: loadAiSession,
  stream: streamReadingChat,
  retry: retryReadingTurn,
  clear: clearAiSession,
};

/** 用户气泡的文案：主文案 + 引用的原文。 */
export function describeReadingAsk(ask: ReadingAsk): string {
  switch (ask.kind) {
    case "sentence":
      return "解析这句";
    case "word":
      return `「${ask.surface}」在这里是什么意思？`;
    case "passage":
      return "解析这段";
    case "question":
      return ask.text;
    case "improve":
      return "改进这句的译文";
  }
}

/** 解析句子、改进译文的回答第一行是【译文】时，取出它作为这一句的建议。 */
function suggestionOf(question: ReadingAsk, answer: string): AssistantMessage["suggestion"] {
  if (question.kind !== "sentence" && question.kind !== "improve") return undefined;
  const text = extractSuggestion(answer);
  return text === null ? undefined : { sentenceId: question.sentenceId, text };
}

export function useReadingConversation(options: ReadingConversationOptions) {
  const api = options.api ?? defaultApi;
  const chat = useChatStream<ReadingAsk>(api);
  const { messages, availability } = chat;
  /** Questions wait for the saved session, so a new turn is never listed twice. */
  const loaded = ref(false);
  const canAsk = computed(
    () => loaded.value && availability.value !== "unconfigured" && options.place() !== null,
  );
  /** 提问时的位置，按回答消息的 id 记：还没存进会话就失败的一轮，重试时用它。 */
  const asked = new Map<number, ReadingPlace>();

  /** 载入本书的会话（打开阅读页时）。失败时抛出，由页面提示；之后照样可以提问。 */
  async function load() {
    try {
      messages.value = (await api.load(options.bookId())).flatMap(toMessages);
    } finally {
      loaded.value = true;
    }
  }

  function toMessages(turn: ReadingTurn): ChatMessage<ReadingAsk>[] {
    const interrupted = turn.status === "pending";
    return [
      {
        id: chat.newMessageId(),
        role: "user",
        text: describeReadingAsk(turn.ask.ask),
        quote: turn.ask.source,
        ask: turn.ask.ask,
      },
      {
        id: chat.newMessageId(),
        role: "assistant",
        text: turn.answer,
        // 存档里仍在等待的一轮不属于这个页面，也不会再有结果。
        status: interrupted ? "error" : turn.status,
        error: interrupted ? "回答没有完成，可以重试。" : turn.error,
        finishReason: turn.finishReason,
        turnId: turn.id,
        refs: turn.refs,
        chapterFile: turn.ask.chapterFile,
        compressed: turn.compressed,
        suggestion: turn.status === "done" ? suggestionOf(turn.ask.ask, turn.answer) : undefined,
      },
    ];
  }

  /** 提一个问题；原文 `quote` 显示在提问气泡里。 */
  function ask(question: ReadingAsk, quote: string | null) {
    const place = options.place();
    if (!loaded.value || !place || availability.value === "unconfigured") return;
    if (question.kind === "question") {
      const text = Array.from(question.text.trim()).slice(0, MAX_QUESTION_CHARS).join("");
      if (!text) return;
      question = { ...question, text };
    }
    const { reply } = chat.appendTurn(
      { text: describeReadingAsk(question), quote, ask: question },
      { chapterFile: place.chapterFile },
    );
    asked.set(reply.id, place);
    send(reply, question, place);
  }

  function send(reply: AssistantMessage, question: ReadingAsk, place: ReadingPlace) {
    const requestId = newRequestId();
    const request: ReadingChatRequest = {
      requestId,
      bookId: options.bookId(),
      chapterFile: place.chapterFile,
      position: place.position,
      focusTranslation: place.focusTranslation,
      ask: question,
    };
    chat.stream(reply, requestId, (onChunk) => api.stream(request, onChunk), {
      onDone: () => answered(question, reply),
    });
  }

  function answered(question: ReadingAsk, reply: AssistantMessage) {
    reply.suggestion = suggestionOf(question, reply.text);
    options.onAnswered?.(question, reply);
  }

  /** 重新回答最后一条失败或已停止的提问；会话里的同一行按它提问时的位置重答。 */
  async function retry() {
    const last = () => {
      if (chat.busy.value) return null;
      const reply = messages.value[messages.value.length - 1];
      const question = messages.value[messages.value.length - 2];
      if (reply?.role !== "assistant" || question?.role !== "user") return null;
      if (reply.status !== "error" && reply.status !== "cancelled") return null;
      return { reply, question };
    };
    let found = last();
    if (!found) return;
    if (found.reply.turnId === undefined) {
      // 刚停止的请求可能还在存这一轮：等它说出存没存，重试才能沿用那一行。
      const { reply } = found;
      await chat.turnSettled(reply);
      found = last();
      if (found?.reply !== reply) return;
    }
    const { reply, question } = found;
    const turnId = reply.turnId;
    if (turnId === undefined) {
      // 还没存进会话就失败了：按当时提问的位置重新问一次。
      const place = asked.get(reply.id);
      if (place) send(reply, question.ask, place);
      return;
    }
    const requestId = newRequestId();
    const bookId = options.bookId();
    chat.stream(reply, requestId, (onChunk) => api.retry(bookId, turnId, requestId, onChunk), {
      onDone: () => answered(question.ask, reply),
    });
  }

  /** 清空本书的全部对话（记忆不受影响）。失败时抛出，由页面提示。 */
  async function clear() {
    chat.stop();
    await api.clear(options.bookId());
    messages.value = [];
    asked.clear();
  }

  return {
    messages,
    availability,
    availabilityError: chat.availabilityError,
    busy: chat.busy,
    canAsk,
    checkAvailability: chat.checkAvailability,
    load,
    ask,
    stop: chat.stop,
    retry,
    clear,
  };
}
