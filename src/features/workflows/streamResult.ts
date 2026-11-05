import type { ChatChunk } from "../../api/ai";
import type { WorkflowRequest } from "../../api/workflows";

export interface WorkflowStream {
  send: (request: WorkflowRequest, onChunk: (chunk: ChatChunk) => void) => Promise<void>;
  cancel: (requestId: string) => Promise<unknown>;
  terminalGraceMs: number;
}

/** Tauri may deliver its final channel event just after the invoke promise settles. */
export async function collectWorkflowResult(
  stream: WorkflowStream,
  request: WorkflowRequest,
  signal: AbortSignal,
  onProgress: (characters: number) => void,
): Promise<string> {
  let answer = "";
  let finished = false;
  let failure: Error | null = null;
  let resolveTerminal!: () => void;
  const terminal = new Promise<void>((resolve) => {
    resolveTerminal = resolve;
  });
  function finish(message?: string) {
    if (finished) return;
    finished = true;
    if (message) failure = new Error(message);
    resolveTerminal();
  }
  const cancel = () => {
    finish("已取消，可继续或重试。");
    void stream.cancel(request.requestId).catch(() => undefined);
  };
  if (signal.aborted) throw new Error("已取消，可继续或重试。");
  signal.addEventListener("abort", cancel, { once: true });
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    // Await transport completion after cancellation so the next request cannot overlap it.
    await stream.send(request, (chunk) => {
      if (finished || signal.aborted) return;
      switch (chunk.kind) {
        case "delta":
          answer += chunk.text;
          onProgress(answer.length);
          if (answer.length > 500_000) {
            finish("AI 输出过长，已停止本次请求。");
            void stream.cancel(request.requestId).catch(() => undefined);
          }
          break;
        case "done":
          finish(
            chunk.finishReason === "length" ? "AI 输出被截断，请缩小处理范围后重试。" : undefined,
          );
          break;
        case "error":
          finish(chunk.message);
          break;
        case "cancelled":
          finish("已取消，可继续或重试。");
          break;
      }
    });
    if (!finished) {
      timeout = setTimeout(() => finish("未收到完整结果，请重试。"), stream.terminalGraceMs);
      await terminal;
    }
    if (signal.aborted) throw new Error("已取消，可继续或重试。");
    if (failure) throw failure;
    return answer;
  } finally {
    clearTimeout(timeout);
    signal.removeEventListener("abort", cancel);
    finished = true;
  }
}
