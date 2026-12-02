import { afterEach, describe, expect, it, vi } from "vitest";
import type {
  AiChatRequest,
  AiService,
  ChatChunk,
  ChatContext,
  SentenceRef,
} from "../../../api/ai";
import {
  TERMINAL_GRACE_MS,
  useAssistantConversation,
  type AssistantApi,
  type AssistantMessage,
} from "./useAssistantConversation";

type ChatService = Pick<AiService, "baseUrl" | "model" | "noAuth" | "hasApiKey">;

const configured: ChatService = {
  baseUrl: "https://api.example.com/v1",
  model: "model-a",
  noAuth: false,
  hasApiKey: true,
};

const context: ChatContext = {
  mode: "reading",
  title: "雪国",
  sourceLang: "ja",
  targetLang: "zh-CN",
  chapterTitle: "第一章",
  glossary: [],
};

const focus: SentenceRef = {
  text: "国境の長いトンネルを抜けると雪国であった。",
  translation: null,
  before: null,
  after: null,
};

interface PendingStream {
  request: AiChatRequest;
  emit: (chunk: ChatChunk) => void;
  resolve: () => void;
  reject: (cause: unknown) => void;
}

/** 可控的假后端：每次 stream 调用挂起，由测试决定推送什么、何时结束。 */
function fakeApi(settings: ChatService = configured) {
  const streams: PendingStream[] = [];
  const api: AssistantApi = {
    getSettings: vi.fn().mockResolvedValue(settings),
    stream: vi.fn(
      (request: AiChatRequest, onChunk: (chunk: ChatChunk) => void) =>
        new Promise<void>((resolve, reject) => {
          streams.push({ request, emit: onChunk, resolve, reject });
        }),
    ),
    cancel: vi.fn().mockResolvedValue(true),
  };
  return { api, streams };
}

async function flush() {
  for (let index = 0; index < 5; index += 1) await Promise.resolve();
}

function setup(settings?: ChatService, getFocus: () => SentenceRef | null = () => focus) {
  const { api, streams } = fakeApi(settings);
  const conversation = useAssistantConversation({
    context: () => context,
    focus: getFocus,
    api,
  });
  return { api, streams, conversation };
}

function lastReply(messages: { value: unknown[] }): AssistantMessage {
  return messages.value[messages.value.length - 1] as AssistantMessage;
}

describe("retry context", () => {
  it("retries against the original chapter even after chapter navigation", async () => {
    const { api, streams } = fakeApi();
    let currentContext = { ...context };
    const conversation = useAssistantConversation({
      context: () => currentContext,
      focus: () => focus,
      api,
    });
    await flush();
    conversation.askFocus();
    await flush();
    streams[0].emit({ kind: "error", message: "失败" });
    currentContext = { ...context, chapterTitle: "第二章" };
    conversation.retry();
    await flush();
    expect(streams[1].request.context.chapterTitle).toBe("第一章");
  });
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useAssistantConversation", () => {
  it("streams deltas into the reply and sends context with the focus sentence", async () => {
    const { streams, conversation } = setup();
    await flush();

    conversation.askQuestion("  这句是什么意思？  ");
    await flush();
    expect(conversation.busy.value).toBe(true);
    expect(streams).toHaveLength(1);
    expect(streams[0].request.context).toEqual(context);
    expect(streams[0].request.ask).toEqual({
      kind: "question",
      text: "这句是什么意思？",
      focus,
    });

    streams[0].emit({ kind: "delta", text: "穿过" });
    expect(lastReply(conversation.messages).status).toBe("streaming");
    streams[0].emit({ kind: "delta", text: "隧道" });
    streams[0].emit({ kind: "done", finishReason: "stop" });
    streams[0].resolve();
    await flush();

    const reply = lastReply(conversation.messages);
    expect(reply.text).toBe("穿过隧道");
    expect(reply.status).toBe("done");
    expect(reply.finishReason).toBe("stop");
    expect(conversation.busy.value).toBe(false);
  });

  it("sends completed turns as history on the next question", async () => {
    const { streams, conversation } = setup();
    await flush();
    conversation.askFocus();
    await flush();
    streams[0].emit({ kind: "delta", text: "解析结果" });
    streams[0].emit({ kind: "done", finishReason: null });

    conversation.askQuestion("再详细一点");
    await flush();
    expect(streams[1].request.history).toEqual([
      { role: "user", ask: { kind: "sentence", sentence: focus } },
      { role: "assistant", text: "解析结果" },
    ]);
  });

  it("stops locally, cancels the backend and ignores late deltas", async () => {
    const { api, streams, conversation } = setup();
    await flush();
    conversation.askFocus();
    await flush();
    streams[0].emit({ kind: "delta", text: "一半" });

    conversation.stop();
    expect(api.cancel).toHaveBeenCalledWith(streams[0].request.requestId);
    expect(lastReply(conversation.messages).status).toBe("cancelled");
    expect(conversation.busy.value).toBe(false);

    streams[0].emit({ kind: "delta", text: "迟到的内容" });
    streams[0].emit({ kind: "cancelled" });
    expect(lastReply(conversation.messages).text).toBe("一半");
  });

  it("aborts the running answer when a new question is asked", async () => {
    const { api, streams, conversation } = setup();
    await flush();
    conversation.askQuestion("第一个问题");
    await flush();
    conversation.askQuestion("第二个问题");
    await flush();

    expect(api.cancel).toHaveBeenCalledWith(streams[0].request.requestId);
    const first = conversation.messages.value[1] as AssistantMessage;
    expect(first.status).toBe("cancelled");
    expect(streams).toHaveLength(2);
    expect(lastReply(conversation.messages).status).toBe("pending");
  });

  it("marks errors and retries the same ask", async () => {
    const { streams, conversation } = setup();
    await flush();
    conversation.askFocus();
    await flush();
    streams[0].emit({ kind: "error", message: "HTTP 401：invalid key" });

    const failed = lastReply(conversation.messages);
    expect(failed.status).toBe("error");
    expect(failed.error).toContain("invalid key");

    conversation.retry();
    await flush();
    expect(streams).toHaveLength(2);
    expect(streams[1].request.ask).toEqual(streams[0].request.ask);
    expect(streams[1].request.requestId).not.toBe(streams[0].request.requestId);
    expect(conversation.messages.value).toHaveLength(2);
  });

  it("reports an invoke rejection as an error", async () => {
    const { streams, conversation } = setup();
    await flush();
    conversation.askQuestion("问题");
    await flush();
    streams[0].reject(new Error("invalid args"));
    await flush();
    expect(lastReply(conversation.messages).error).toContain("invalid args");
  });

  it("finishes after a grace period when no terminal event arrives", async () => {
    vi.useFakeTimers();
    const { streams, conversation } = setup();
    await flush();
    conversation.askQuestion("问题");
    await flush();
    streams[0].emit({ kind: "delta", text: "部分回答" });
    streams[0].resolve();
    await flush();
    expect(lastReply(conversation.messages).status).toBe("streaming");

    vi.advanceTimersByTime(TERMINAL_GRACE_MS);
    expect(lastReply(conversation.messages).status).toBe("done");
  });

  it("does not send while the service is unconfigured", async () => {
    const { streams, conversation } = setup({ ...configured, hasApiKey: false });
    await flush();
    expect(conversation.availability.value).toBe("unconfigured");
    expect(conversation.canAsk.value).toBe(false);

    conversation.askQuestion("问题");
    await flush();
    expect(streams).toHaveLength(0);
    expect(conversation.messages.value).toHaveLength(0);
  });

  it("rechecks settings before sending if they were not ready", async () => {
    const { api, streams } = fakeApi();
    vi.mocked(api.getSettings).mockRejectedValueOnce(new Error("db locked"));
    const conversation = useAssistantConversation({
      context: () => context,
      focus: () => focus,
      api,
    });
    await flush();
    expect(conversation.availability.value).toBe("error");
    expect(conversation.availabilityError.value).toContain("db locked");

    conversation.askQuestion("问题");
    await flush();
    expect(conversation.availability.value).toBe("ready");
    expect(streams).toHaveLength(1);
  });

  it("clear stops the running answer and empties the conversation", async () => {
    const { api, streams, conversation } = setup();
    await flush();
    conversation.askFocus();
    await flush();
    conversation.clear();

    expect(api.cancel).toHaveBeenCalledWith(streams[0].request.requestId);
    expect(conversation.messages.value).toEqual([]);
    expect(conversation.queryHistory.value).toEqual([]);
    expect(conversation.busy.value).toBe(false);
  });

  it("records sentence asks in the query history with the answer summary", async () => {
    const { streams, conversation } = setup();
    await flush();
    conversation.askFocus();
    await flush();
    expect(conversation.queryHistory.value[0]).toMatchObject({ kind: "句", term: focus.text });

    streams[0].emit({ kind: "delta", text: "**穿过长长的隧道，就是雪国。**\n\n详解……" });
    streams[0].emit({ kind: "done", finishReason: "stop" });
    expect(conversation.queryHistory.value[0].meaning).toBe("穿过长长的隧道，就是雪国。");
  });

  it("ignores the focus action when there is no focus sentence", async () => {
    const { streams, conversation } = setup(configured, () => null);
    await flush();
    conversation.askFocus();
    await flush();
    expect(streams).toHaveLength(0);
  });
});
