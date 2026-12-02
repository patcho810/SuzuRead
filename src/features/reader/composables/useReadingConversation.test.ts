import { effectScope } from "vue";
import { describe, expect, it, vi } from "vitest";
import type { ChatChunk, ReadingAsk, ReadingChatRequest, ReadingTurn } from "../../../api/ai";
import type { AssistantMessage } from "../../assistant/model/chatRequest";
import {
  useReadingConversation,
  type ReadingConversationApi,
  type ReadingPlace,
} from "./useReadingConversation";

interface PendingStream {
  request: ReadingChatRequest | { turnId: number };
  emit: (chunk: ChatChunk) => void;
  /** Ends the command, with the id of the turn it saved. */
  resolve: (turnId?: number | null) => void;
}

const here: ReadingPlace = {
  chapterFile: "content/ch2.json",
  position: { blockId: "b4", sentenceId: "s4" },
  focusTranslation: "草稿",
};

function savedTurn(overrides: Partial<ReadingTurn> = {}): ReadingTurn {
  return {
    id: 1,
    chapterId: "ch1",
    ask: {
      ask: { kind: "sentence", sentenceId: "s1" },
      chapterFile: "content/ch1.json",
      position: { blockId: "b1", sentenceId: "s1" },
      focusTranslation: null,
      source: "国境の長いトンネルを抜けると雪国であった。",
    },
    answer: "解析见 [P1]。",
    status: "done",
    refs: { "1": "b1" },
    finishReason: "stop",
    error: null,
    compressed: false,
    createdAt: "2026-12-01 10:00:00",
    ...overrides,
  };
}

/** 可控的假后端：每次提问 / 重试挂起，由测试决定推送什么、何时结束。 */
function setup(
  saved: ReadingTurn[] = [],
  place: () => ReadingPlace | null = () => here,
  onAnswered?: (question: ReadingAsk, reply: AssistantMessage) => void,
) {
  const streams: PendingStream[] = [];
  const pending = (request: PendingStream["request"], emit: (chunk: ChatChunk) => void) =>
    new Promise<number | null>((done) =>
      streams.push({ request, emit, resolve: (turnId = null) => done(turnId) }),
    );
  let release: (turns: ReadingTurn[]) => void = () => undefined;
  const api: ReadingConversationApi = {
    getSettings: vi.fn().mockResolvedValue({
      baseUrl: "https://api.example.com/v1",
      model: "model-a",
      noAuth: false,
      hasApiKey: true,
    }),
    cancel: vi.fn().mockResolvedValue(true),
    load: vi.fn(() => new Promise<ReadingTurn[]>((resolve) => (release = resolve))),
    stream: vi.fn((request, onChunk) => pending(request, onChunk)),
    retry: vi.fn((_book, turnId, _request, onChunk) => pending({ turnId }, onChunk)),
    clear: vi.fn().mockResolvedValue(undefined),
  };
  const conversation = useReadingConversation({
    bookId: () => "book-1",
    place,
    onAnswered,
    api,
  });
  const loaded = conversation.load();
  return {
    api,
    streams,
    conversation,
    finishLoad: async () => {
      release(saved);
      await loaded;
    },
  };
}

async function flush() {
  for (let index = 0; index < 5; index += 1) await Promise.resolve();
}

function reply(messages: { value: unknown[] }, index = messages.value.length - 1) {
  return messages.value[index] as AssistantMessage;
}

describe("useReadingConversation", () => {
  it("shows the saved session, with a turn left pending as one to retry", async () => {
    const { conversation, finishLoad } = setup([
      savedTurn(),
      savedTurn({ id: 2, answer: "", status: "pending", refs: {}, compressed: true }),
    ]);
    await finishLoad();
    const messages = conversation.messages.value;

    expect(messages.map((item) => item.role)).toEqual(["user", "assistant", "user", "assistant"]);
    expect(messages[0]).toMatchObject({
      text: "解析这句",
      quote: "国境の長いトンネルを抜けると雪国であった。",
    });
    expect(messages[1]).toMatchObject({
      turnId: 1,
      refs: { "1": "b1" },
      chapterFile: "content/ch1.json",
      status: "done",
    });
    expect(messages[3]).toMatchObject({ turnId: 2, status: "error", compressed: true });
  });

  it("takes questions only once the saved session is in", async () => {
    const { conversation, streams, finishLoad } = setup([savedTurn()]);
    expect(conversation.canAsk.value).toBe(false);
    conversation.ask({ kind: "question", text: "这是谁说的？", focusSentenceId: null }, null);
    await finishLoad();
    await flush();

    expect(streams).toHaveLength(0);
    expect(conversation.canAsk.value).toBe(true);
    conversation.ask({ kind: "question", text: "这是谁说的？", focusSentenceId: null }, null);
    await flush();
    expect(conversation.messages.value.map((item) => item.text)).toEqual([
      "解析这句",
      "解析见 [P1]。",
      "这是谁说的？",
      "",
    ]);
  });

  it("waits for a stopped request's turn before retrying, so the saved row is reused", async () => {
    const { api, conversation, streams, finishLoad } = setup();
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    conversation.stop();
    void conversation.retry();
    await flush();
    expect(streams).toHaveLength(1);

    streams[0].emit({ kind: "turn", turnId: 9 });
    await flush();
    expect(api.retry).toHaveBeenCalledWith("book-1", 9, expect.any(String), expect.any(Function));
    expect(api.stream).toHaveBeenCalledTimes(1);
  });

  it("takes the saved turn from the command's result when its event comes late", async () => {
    const { api, conversation, streams, finishLoad } = setup();
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    conversation.stop();
    void conversation.retry();
    streams[0].resolve(9);
    await flush();

    expect(api.retry).toHaveBeenCalledWith("book-1", 9, expect.any(String), expect.any(Function));
    expect(api.stream).toHaveBeenCalledTimes(1);
  });

  it("sends nothing for a retry still waiting when the page goes", async () => {
    const scope = effectScope();
    const { api, conversation, streams, finishLoad } = scope.run(() => setup())!;
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    conversation.stop();
    void conversation.retry();
    scope.stop();
    streams[0].resolve(9);
    await flush();

    expect(api.retry).not.toHaveBeenCalled();
    expect(api.stream).toHaveBeenCalledTimes(1);
  });

  it("asks again when the stopped request ended without saving its turn", async () => {
    const { api, conversation, streams, finishLoad } = setup();
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    conversation.stop();
    void conversation.retry();
    streams[0].emit({ kind: "error", message: "章节不属于本书" });
    streams[0].resolve(null);
    await flush();

    expect(api.retry).not.toHaveBeenCalled();
    expect(api.stream).toHaveBeenCalledTimes(2);
  });

  it("keeps the turn id that arrives after a stop, so retrying reuses the saved row", async () => {
    const { api, conversation, streams, finishLoad } = setup();
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    conversation.stop();
    streams[0].emit({ kind: "turn", turnId: 9 });
    conversation.retry();
    await flush();

    expect(api.retry).toHaveBeenCalledWith("book-1", 9, expect.any(String), expect.any(Function));
    expect(streams).toHaveLength(2);
  });

  it("sends where the reader is and takes the turn id and links from the stream", async () => {
    const { conversation, streams, finishLoad } = setup();
    await finishLoad();
    const ask: ReadingAsk = { kind: "sentence", sentenceId: "s4" };
    conversation.ask(ask, "原文");
    await flush();

    expect(streams[0].request).toMatchObject({ bookId: "book-1", ...here, ask });
    streams[0].emit({ kind: "turn", turnId: 7 });
    streams[0].emit({ kind: "delta", text: "见 [P4]" });
    streams[0].emit({ kind: "done", finishReason: "stop", refs: { "4": "b4" } });

    expect(reply(conversation.messages)).toMatchObject({
      turnId: 7,
      text: "见 [P4]",
      status: "done",
      refs: { "4": "b4" },
      chapterFile: "content/ch2.json",
    });
  });

  it("trims a question and ignores a blank one", async () => {
    const { conversation, streams, finishLoad } = setup();
    await finishLoad();
    conversation.ask({ kind: "question", text: "   ", focusSentenceId: null }, null);
    conversation.ask({ kind: "question", text: "  为什么？ ", focusSentenceId: "s4" }, "原文");
    await flush();

    expect(streams).toHaveLength(1);
    expect((streams[0].request as ReadingChatRequest).ask).toEqual({
      kind: "question",
      text: "为什么？",
      focusSentenceId: "s4",
    });
  });

  it("retries a saved turn in place, by its id", async () => {
    const { api, conversation, streams, finishLoad } = setup([
      savedTurn({ id: 3, answer: "半截", status: "error", error: "网络错误" }),
    ]);
    await finishLoad();
    conversation.retry();
    await flush();

    expect(api.retry).toHaveBeenCalledWith("book-1", 3, expect.any(String), expect.any(Function));
    expect(conversation.messages.value).toHaveLength(2);
    expect(reply(conversation.messages)).toMatchObject({
      text: "",
      status: "pending",
      error: null,
    });
    expect(reply(conversation.messages).refs).toBeUndefined();
    streams[0].emit({ kind: "turn", turnId: 3 });
    streams[0].emit({ kind: "delta", text: "完整回答" });
    streams[0].emit({ kind: "done", finishReason: "stop" });
    expect(reply(conversation.messages)).toMatchObject({ text: "完整回答", status: "done" });
  });

  it("asks again from where it was asked when the turn never got saved", async () => {
    let place = here;
    const { api, conversation, streams, finishLoad } = setup([], () => place);
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    streams[0].emit({ kind: "error", message: "读取章节失败" });
    place = { ...here, chapterFile: "content/ch3.json" };
    conversation.retry();
    await flush();

    expect(api.retry).not.toHaveBeenCalled();
    expect(streams).toHaveLength(2);
    expect(streams[1].request).toMatchObject({ chapterFile: "content/ch2.json" });
    expect(conversation.messages.value).toHaveLength(2);
    expect(reply(conversation.messages).status).toBe("pending");
  });

  it("clears the saved session and stops the answer in progress", async () => {
    const { api, conversation, finishLoad } = setup([savedTurn()]);
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();
    await conversation.clear();

    expect(api.cancel).toHaveBeenCalledTimes(1);
    expect(api.clear).toHaveBeenCalledWith("book-1");
    expect(conversation.messages.value).toEqual([]);
  });

  it("keeps the messages when clearing fails", async () => {
    const { api, conversation, finishLoad } = setup([savedTurn()]);
    await finishLoad();
    vi.mocked(api.clear).mockRejectedValueOnce(new Error("磁盘已满"));

    await expect(conversation.clear()).rejects.toThrow("磁盘已满");
    expect(conversation.messages.value).toHaveLength(2);
  });

  it("cannot ask while the chapter is loading", async () => {
    const { conversation, streams, finishLoad } = setup([], () => null);
    await finishLoad();
    conversation.ask({ kind: "sentence", sentenceId: "s4" }, "原文");
    await flush();

    expect(conversation.canAsk.value).toBe(false);
    expect(streams).toHaveLength(0);
    expect(conversation.messages.value).toEqual([]);
  });

  it("offers the 【译文】 line of a sentence or improve answer as that sentence's suggestion", async () => {
    const answered = vi.fn();
    const { conversation, streams, finishLoad } = setup([], () => here, answered);
    await finishLoad();
    conversation.ask({ kind: "improve", sentenceId: "s4" }, "原文");
    await flush();
    streams[0].emit({ kind: "delta", text: "【译文】穿过隧道，便是雪国。\n改了语序。" });
    streams[0].emit({ kind: "done", finishReason: "stop" });

    const improved = reply(conversation.messages);
    expect(improved.suggestion).toEqual({ sentenceId: "s4", text: "穿过隧道，便是雪国。" });
    expect(answered).toHaveBeenCalledWith({ kind: "improve", sentenceId: "s4" }, improved);

    conversation.ask({ kind: "question", text: "为什么？", focusSentenceId: "s4" }, null);
    await flush();
    streams[1].emit({ kind: "delta", text: "【译文】不是建议" });
    streams[1].emit({ kind: "done", finishReason: "stop" });
    expect(reply(conversation.messages).suggestion).toBeUndefined();
  });

  it("finds the suggestion in saved answers and again after a retry", async () => {
    const answered = vi.fn();
    const { conversation, streams, finishLoad } = setup(
      [
        savedTurn({ answer: "【译文】旧建议" }),
        savedTurn({
          id: 2,
          ask: { ...savedTurn().ask, ask: { kind: "improve", sentenceId: "s2" } },
          answer: "",
          status: "error",
        }),
      ],
      () => here,
      answered,
    );
    await finishLoad();
    expect(reply(conversation.messages, 1).suggestion).toEqual({
      sentenceId: "s1",
      text: "旧建议",
    });

    conversation.retry();
    await flush();
    streams[0].emit({ kind: "delta", text: "【译文】新建议" });
    streams[0].emit({ kind: "done", finishReason: "stop" });
    expect(reply(conversation.messages).suggestion).toEqual({ sentenceId: "s2", text: "新建议" });
    expect(answered).toHaveBeenCalledTimes(1);
  });
});
