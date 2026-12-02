// 翻译页的 AI 对话：内存里的对话，历史由前端整理后随请求发送。
// 页面只提供上下文与「当前句」两个 getter；提示词由 Rust 侧拼接，这里只提交结构化的提问。
// 流式回答的状态机在 useChatStream；阅读页用的是按书存档的 useReadingConversation。
import { computed, ref } from "vue";
import {
  cancelAiChat,
  serviceForRole,
  streamAiChat,
  type AiChatRequest,
  type ChatAsk,
  type ChatChunk,
  type ChatContext,
  type SentenceRef,
} from "../../../api/ai";
import type { Block, Sentence, Token } from "../../../types/srpkg";
import {
  buildHistory,
  describeAsk,
  newRequestId,
  summarizeAnswer,
  toSentenceRef,
} from "../model/chatRequest";
import { useChatStream, type ChatStreamApi } from "./useChatStream";

export type { AssistantMessage, ChatMessage, UserMessage } from "../model/chatRequest";
export { TERMINAL_GRACE_MS, type AiAvailability } from "./useChatStream";

export type QueryItem = {
  id: number;
  term: string;
  phonetic: string | null;
  meaning: string;
  kind: "词" | "句";
  createdAt: string;
};

export interface AssistantApi extends ChatStreamApi {
  stream(request: AiChatRequest, onChunk: (chunk: ChatChunk) => void): Promise<void>;
}

export interface AssistantConversationOptions {
  /** 当前书 / 工程的上下文；尚未加载时返回 null（此时不能提问）。 */
  context: () => ChatContext | null;
  /** 面板里的「当前句」；自由提问会附带它。 */
  focus: () => SentenceRef | null;
  api?: AssistantApi;
}

const defaultApi: AssistantApi = {
  getSettings: () => serviceForRole("chat"),
  stream: streamAiChat,
  cancel: cancelAiChat,
};

/** 单个提问的字数上限，与 Rust 侧一致。 */
export const MAX_QUESTION_CHARS = 2000;

export function useAssistantConversation(options: AssistantConversationOptions) {
  const api = options.api ?? defaultApi;
  const chat = useChatStream<ChatAsk>(api);
  const { messages, availability } = chat;
  const queryHistory = ref<QueryItem[]>([]);
  let nextQueryId = 1;
  // 重试可能发生在切章之后，必须沿用原提问的上下文。
  const origins = new Map<number, ChatContext>();

  const canAsk = computed(
    () => availability.value !== "unconfigured" && options.context() !== null,
  );

  /** 解析「当前句」。 */
  function askFocus() {
    const sentence = options.focus();
    if (sentence) send({ kind: "sentence", sentence });
  }

  /** 结合所在句解释一个词（查词弹窗的「问 AI」）。 */
  function askWord(token: Token, sentence: Sentence, blocks: Block[]) {
    send({
      kind: "word",
      surface: token.surface,
      lemma: token.lemma,
      reading: token.phonetic,
      sentence: toSentenceRef(blocks, sentence),
    });
  }

  /** 自由提问；附带当前句（如果有）。 */
  function askQuestion(text: string) {
    const trimmed = Array.from(text.trim()).slice(0, MAX_QUESTION_CHARS).join("");
    if (!trimmed) return;
    send({ kind: "question", text: trimmed, focus: options.focus() });
  }

  /** 重新回答最后一条失败或已停止的提问。 */
  function retry() {
    if (chat.busy.value) return;
    const last = messages.value[messages.value.length - 1];
    const question = messages.value[messages.value.length - 2];
    if (!last || last.role !== "assistant" || question?.role !== "user") return;
    if (last.status !== "error" && last.status !== "cancelled") return;
    messages.value.splice(messages.value.length - 2, 2);
    send(question.ask, origins.get(question.id));
    origins.delete(question.id);
  }

  function clear() {
    chat.stop();
    messages.value = [];
    queryHistory.value = [];
    origins.clear();
  }

  function send(ask: ChatAsk, originContext?: ChatContext) {
    const context = originContext ?? options.context();
    if (!context || availability.value === "unconfigured") return;
    chat.stop();

    const history = buildHistory(messages.value);
    const { question, reply } = chat.appendTurn({ ...describeAsk(ask), ask });
    origins.set(question.id, context);
    const requestId = newRequestId();
    const query = recordQuery(ask);
    chat.stream(
      reply,
      requestId,
      (onChunk) => api.stream({ requestId, context, history, ask }, onChunk),
      {
        onDone: () => {
          if (query) query.meaning = summarizeAnswer(reply.text) || query.meaning;
        },
      },
    );
  }

  /** 句 / 词提问记入查询记录（翻译页的历史面板展示），回答完成后回填摘要。 */
  function recordQuery(ask: ChatAsk): QueryItem | null {
    if (ask.kind === "question") return null;
    queryHistory.value.unshift({
      id: nextQueryId++,
      term: ask.kind === "word" ? ask.surface : ask.sentence.text,
      phonetic: ask.kind === "word" ? ask.reading : null,
      meaning: "等待回答…",
      kind: ask.kind === "word" ? "词" : "句",
      createdAt: new Date().toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" }),
    });
    queryHistory.value.splice(50);
    return queryHistory.value[0];
  }

  return {
    messages,
    queryHistory,
    availability,
    availabilityError: chat.availabilityError,
    busy: chat.busy,
    canAsk,
    checkAvailability: chat.checkAvailability,
    askFocus,
    askWord,
    askQuestion,
    stop: chat.stop,
    retry,
    clear,
  };
}
