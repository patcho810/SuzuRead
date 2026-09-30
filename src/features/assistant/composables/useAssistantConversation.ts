// 阅读与翻译共用的 AI 对话状态机：真实流式回答、停止 / 重试 / 清空，以及可用性检查。
// 页面只提供上下文与「当前句」两个 getter；提示词由 Rust 侧拼接，这里只提交结构化的提问。
import { computed, getCurrentScope, onScopeDispose, ref } from "vue";
import {
  cancelAiChat,
  getAiSettings,
  streamAiChat,
  type AiChatRequest,
  type AiSettings,
  type ChatAsk,
  type ChatChunk,
  type ChatContext,
  type SentenceRef,
} from "../../../api/ai";
import type { Block, Sentence, Token } from "../../../types/srpkg";
import type { HistorySource, NewHistory } from "../../../api/history";
import { archiveResult, describeHistoryAsk, type QueryArchive } from "../../history/queryArchive";
import {
  buildHistory,
  describeAsk,
  newRequestId,
  summarizeAnswer,
  toSentenceRef,
  type AssistantMessage,
  type ChatMessage,
  type UserMessage,
} from "../model/chatRequest";

export type { AssistantMessage, ChatMessage, UserMessage } from "../model/chatRequest";

export type AiAvailability = "checking" | "ready" | "unconfigured" | "error";

export type QueryItem = {
  id: number;
  term: string;
  phonetic: string | null;
  meaning: string;
  kind: "词" | "句";
  createdAt: string;
};

export interface AssistantApi {
  getSettings(): Promise<AiSettings>;
  stream(request: AiChatRequest, onChunk: (chunk: ChatChunk) => void): Promise<void>;
  cancel(requestId: string): Promise<boolean>;
}

export interface AssistantConversationOptions {
  /** 当前书 / 工程的上下文；尚未加载时返回 null（此时不能提问）。 */
  context: () => ChatContext | null;
  /** 面板里的「当前句」；自由提问会附带它。 */
  focus: () => SentenceRef | null;
  api?: AssistantApi;
  archive?: QueryArchive;
}

const defaultApi: AssistantApi = {
  getSettings: getAiSettings,
  stream: streamAiChat,
  cancel: cancelAiChat,
};

/** invoke 已返回但终止事件还没到时的等待时间（Channel 事件与命令结果分两路送达）。 */
export const TERMINAL_GRACE_MS = 1500;
/** 单个提问的字数上限，与 Rust 侧一致。 */
export const MAX_QUESTION_CHARS = 2000;

interface ActiveRequest {
  requestId: string;
  reply: AssistantMessage;
  finished: boolean;
  graceTimer: ReturnType<typeof setTimeout> | null;
  historyInput: Omit<NewHistory, "translation"> | null;
}

export function useAssistantConversation(options: AssistantConversationOptions) {
  const api = options.api ?? defaultApi;
  const messages = ref<ChatMessage[]>([]);
  const queryHistory = ref<QueryItem[]>([]);
  const availability = ref<AiAvailability>("checking");
  const availabilityError = ref<string | null>(null);
  let active: ActiveRequest | null = null;
  let nextMessageId = 1;
  let nextQueryId = 1;
  let settingsCheck: Promise<AiAvailability> | null = null;
  // 重试可能发生在切章之后，必须沿用原提问的上下文与归档位置。
  const origins = new Map<number, { context: ChatContext; source: HistorySource | null }>();

  const busy = computed(() =>
    messages.value.some(
      (item) =>
        item.role === "assistant" && (item.status === "pending" || item.status === "streaming"),
    ),
  );
  const canAsk = computed(
    () => availability.value !== "unconfigured" && options.context() !== null,
  );

  function checkAvailability(): Promise<AiAvailability> {
    settingsCheck ??= (async () => {
      try {
        const settings = await api.getSettings();
        const configured =
          settings.baseUrl.trim().length > 0 &&
          settings.model.trim().length > 0 &&
          (settings.noAuth || settings.hasApiKey);
        availability.value = configured ? "ready" : "unconfigured";
        availabilityError.value = null;
      } catch (cause) {
        availability.value = "error";
        availabilityError.value = `读取 AI 配置失败：${String(cause)}`;
      } finally {
        settingsCheck = null;
      }
      return availability.value;
    })();
    return settingsCheck;
  }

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

  /** 停止当前回答：界面立即标记为已停止，后端取消请求在后台进行。 */
  function stop() {
    const current = active;
    if (!current) return;
    finish(current, "cancelled");
    void api.cancel(current.requestId).catch(() => undefined);
  }

  /** 重新回答最后一条失败或已停止的提问。 */
  function retry() {
    if (busy.value) return;
    const last = messages.value[messages.value.length - 1];
    const question = messages.value[messages.value.length - 2];
    if (!last || last.role !== "assistant" || question?.role !== "user") return;
    if (last.status !== "error" && last.status !== "cancelled") return;
    messages.value.splice(messages.value.length - 2, 2);
    send(question.ask, origins.get(question.id));
    origins.delete(question.id);
  }

  function clear() {
    stop();
    messages.value = [];
    queryHistory.value = [];
    origins.clear();
  }

  function send(ask: ChatAsk, origin?: { context: ChatContext; source: HistorySource | null }) {
    const context = origin?.context ?? options.context();
    if (!context || availability.value === "unconfigured") return;
    if (active) stop();

    const history = buildHistory(messages.value);
    const { text, quote } = describeAsk(ask, context.mode);
    const question: UserMessage = { id: nextMessageId++, role: "user", text, quote, ask };
    const source = origin
      ? origin.source
      : options.archive
        ? { ...options.archive.source() }
        : null;
    origins.set(question.id, { context, source });
    messages.value.push(question);
    messages.value.push({
      id: nextMessageId++,
      role: "assistant",
      text: "",
      status: "pending",
      error: null,
      finishReason: null,
    });
    // 取回响应式代理，后续修改才能触发渲染。
    const reply = messages.value[messages.value.length - 1] as AssistantMessage;
    const request: ActiveRequest = {
      requestId: newRequestId(),
      reply,
      finished: false,
      graceTimer: null,
      historyInput: null,
    };
    if (source) {
      request.historyInput = {
        requestId: request.requestId,
        origin: "ai",
        lang: context.sourceLang,
        source,
        ...describeHistoryAsk(ask),
      };
    }
    active = request;
    const query = recordQuery(ask);
    void run(request, { requestId: request.requestId, context, history, ask }, query);
  }

  async function run(request: ActiveRequest, payload: AiChatRequest, query: QueryItem | null) {
    if (availability.value !== "ready") {
      const state = await checkAvailability();
      if (request.finished) return;
      if (state === "unconfigured") {
        fail(request, "尚未配置 AI 服务，请先到「设置 → AI 服务」完成配置。");
        return;
      }
      // 读取配置失败时仍然尝试发送，由后端给出准确错误。
    }
    try {
      await api.stream(payload, (chunk) => onChunk(request, chunk, query));
      if (!request.finished) {
        request.graceTimer = setTimeout(() => {
          if (request.finished) return;
          if (request.reply.text) finish(request, "done");
          else fail(request, "回答意外中断，请重试。");
        }, TERMINAL_GRACE_MS);
      }
    } catch (cause) {
      fail(request, `请求失败：${String(cause)}`);
    }
  }

  function onChunk(request: ActiveRequest, chunk: ChatChunk, query: QueryItem | null) {
    if (request.finished) return;
    const reply = request.reply;
    switch (chunk.kind) {
      case "delta":
        reply.text += chunk.text;
        reply.status = "streaming";
        break;
      case "done":
        reply.finishReason = chunk.finishReason;
        finish(request, "done");
        if (query) query.meaning = summarizeAnswer(reply.text) || query.meaning;
        if (options.archive && request.historyInput && reply.text.trim()) {
          archiveResult(options.archive, { ...request.historyInput, translation: reply.text });
        }
        break;
      case "cancelled":
        finish(request, "cancelled");
        break;
      case "error":
        fail(request, chunk.message);
        break;
    }
  }

  function finish(request: ActiveRequest, status: "done" | "cancelled") {
    if (request.finished) return;
    request.finished = true;
    if (request.graceTimer) clearTimeout(request.graceTimer);
    request.reply.status = status;
    if (active === request) active = null;
  }

  function fail(request: ActiveRequest, message: string) {
    if (request.finished) return;
    request.finished = true;
    if (request.graceTimer) clearTimeout(request.graceTimer);
    request.reply.status = "error";
    request.reply.error = message;
    if (active === request) active = null;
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

  void checkAvailability();
  // 离开页面时取消进行中的回答，避免后端继续消耗 token。
  if (getCurrentScope()) onScopeDispose(stop);

  return {
    messages,
    queryHistory,
    availability,
    availabilityError,
    busy,
    canAsk,
    checkAvailability,
    askFocus,
    askWord,
    askQuestion,
    stop,
    retry,
    clear,
  };
}
