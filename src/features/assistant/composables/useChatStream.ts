// 流式回答的通用状态机：消息列表、可用性检查、停止，以及终止事件与宽限计时。
// 阅读页（本书存档的会话）和翻译页（内存里的对话）各自决定怎么发请求、怎么重试和清空。
import { computed, getCurrentScope, onScopeDispose, ref, type Ref } from "vue";
import type { AiService, ChatChunk } from "../../../api/ai";
import type { AssistantMessage, ChatMessage, UserMessage } from "../model/chatRequest";

export type AiAvailability = "checking" | "ready" | "unconfigured" | "error";

type ChatService = Pick<AiService, "baseUrl" | "model" | "noAuth" | "hasApiKey">;

export interface ChatStreamApi {
  /** 对话用途的服务；未配置时为 null。 */
  getSettings(): Promise<ChatService | null>;
  cancel(requestId: string): Promise<boolean>;
}

/** invoke 已返回但终止事件还没到时的等待时间（Channel 事件与命令结果分两路送达）。 */
export const TERMINAL_GRACE_MS = 1500;

/** Sends the request; a reading request resolves with the id of the turn it saved, if any. */
type Send = (onChunk: (chunk: ChatChunk) => void) => Promise<number | null | void>;
type Hooks = { onDone?: () => void };

interface ActiveRequest {
  requestId: string;
  reply: AssistantMessage;
  finished: boolean;
  graceTimer: ReturnType<typeof setTimeout> | null;
  /** Resolves once it is known whether this request saved a turn (stopping does not tell it). */
  turnSettled: Promise<void>;
  settleTurn: () => void;
}

export function useChatStream<A>(api: ChatStreamApi) {
  const messages = ref<ChatMessage<A>[]>([]) as Ref<ChatMessage<A>[]>;
  const availability = ref<AiAvailability>("checking");
  const availabilityError = ref<string | null>(null);
  let active: ActiveRequest | null = null;
  /** The request each reply is currently being answered by (a retry takes the reply over). */
  const owners = new WeakMap<AssistantMessage, ActiveRequest>();
  let nextMessageId = 1;
  let disposed = false;
  let settingsCheck: Promise<AiAvailability> | null = null;

  const busy = computed(() =>
    messages.value.some(
      (item) =>
        item.role === "assistant" && (item.status === "pending" || item.status === "streaming"),
    ),
  );

  function checkAvailability(): Promise<AiAvailability> {
    settingsCheck ??= (async () => {
      try {
        const settings = await api.getSettings();
        const configured =
          settings !== null &&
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

  function newMessageId() {
    return nextMessageId++;
  }

  /** 追加一问和一条等待中的回答；返回两者的响应式代理，之后对它们的修改才会触发渲染。 */
  function appendTurn(
    question: Omit<UserMessage<A>, "id" | "role">,
    extra: Partial<AssistantMessage> = {},
  ): { question: UserMessage<A>; reply: AssistantMessage } {
    messages.value.push({ id: newMessageId(), role: "user", ...question });
    messages.value.push({
      id: newMessageId(),
      role: "assistant",
      text: "",
      status: "pending",
      error: null,
      finishReason: null,
      ...extra,
    });
    const count = messages.value.length;
    return {
      question: messages.value[count - 2] as UserMessage<A>,
      reply: messages.value[count - 1] as AssistantMessage,
    };
  }

  /**
   * 把一次请求的回答流进 `reply`（重试时传入原来那条，先清空）。进行中的回答先停止。
   * 阅读页这一轮的 id 记在 `reply.turnId`；`onDone` 在回答正常完成后调用。离开页面后不再发送。
   */
  function stream(reply: AssistantMessage, requestId: string, send: Send, hooks: Hooks = {}) {
    if (disposed) return;
    if (active) stop();
    Object.assign(reply, {
      text: "",
      status: "pending",
      error: null,
      finishReason: null,
      refs: undefined,
      suggestion: undefined,
    });
    let settleTurn = () => undefined as void;
    const turnSettled = new Promise<void>((resolve) => (settleTurn = resolve));
    const request: ActiveRequest = {
      requestId,
      reply,
      finished: false,
      graceTimer: null,
      turnSettled,
      settleTurn,
    };
    active = request;
    owners.set(reply, request);
    void run(request, send, hooks);
  }

  async function run(request: ActiveRequest, send: Send, hooks: Hooks) {
    if (availability.value !== "ready") {
      const state = await checkAvailability();
      if (request.finished || state === "unconfigured") {
        request.settleTurn();
        fail(request, "尚未配置 AI 服务，请先到「设置 → AI 服务」完成配置。");
        return;
      }
      // 读取配置失败时仍然尝试发送，由后端给出准确错误。
    }
    try {
      const saved = await send((chunk) => onChunk(request, chunk, hooks));
      // The result comes only after the turn was saved, even when its event is still on the way.
      if (typeof saved === "number") keepTurn(request, saved);
      request.settleTurn();
      if (!request.finished) {
        request.graceTimer = setTimeout(() => {
          if (request.finished) return;
          if (request.reply.text) finish(request, "done");
          else fail(request, "回答意外中断，请重试。");
        }, TERMINAL_GRACE_MS);
      }
    } catch (cause) {
      request.settleTurn();
      fail(request, `请求失败：${String(cause)}`);
    }
  }

  /** The turn is saved even when the answer was stopped first; a retry must reuse it. */
  function keepTurn(request: ActiveRequest, turnId: number) {
    if (owners.get(request.reply) === request) request.reply.turnId = turnId;
    request.settleTurn();
  }

  function onChunk(request: ActiveRequest, chunk: ChatChunk, hooks: Hooks) {
    const reply = request.reply;
    if (chunk.kind === "turn") {
      keepTurn(request, chunk.turnId);
      return;
    }
    // The turn is a request's first event; once another one arrives, no turn is coming.
    request.settleTurn();
    if (request.finished) return;
    switch (chunk.kind) {
      case "delta":
        reply.text += chunk.text;
        reply.status = "streaming";
        break;
      case "done":
        reply.finishReason = chunk.finishReason;
        if (chunk.refs) reply.refs = chunk.refs;
        finish(request, "done");
        hooks.onDone?.();
        break;
      case "cancelled":
        finish(request, "cancelled");
        break;
      case "error":
        fail(request, chunk.message);
        break;
    }
  }

  /** Resolves once the request answering `reply` has saved its turn (on `reply.turnId`) or never will. */
  function turnSettled(reply: AssistantMessage): Promise<void> {
    return owners.get(reply)?.turnSettled ?? Promise.resolve();
  }

  /** 停止当前回答：界面立即标记为已停止，后端取消请求在后台进行。 */
  function stop() {
    const current = active;
    if (!current) return;
    finish(current, "cancelled");
    void api.cancel(current.requestId).catch(() => undefined);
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

  void checkAvailability();
  // 离开页面时取消进行中的回答，避免后端继续消耗 token。
  if (getCurrentScope()) {
    onScopeDispose(() => {
      disposed = true;
      stop();
    });
  }

  return {
    messages,
    availability,
    availabilityError,
    busy,
    checkAvailability,
    newMessageId,
    appendTurn,
    stream,
    stop,
    turnSettled,
  };
}
