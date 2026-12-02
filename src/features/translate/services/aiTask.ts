import { cancelAiChat, streamAiTask, type AiTaskRequest, type ChatChunk } from "../../../api/ai";

/** The task was stopped by the user. */
export class AiTaskCancelled extends Error {
  constructor() {
    super("已停止");
  }
}

/** The command can return slightly before its last event is delivered. */
const TERMINAL_GRACE_MS = 1500;

const defaultApi = { stream: streamAiTask, cancel: cancelAiChat };

/**
 * Run a one-shot AI task and collect its whole answer.
 * Rejects with the provider's message on failure and with AiTaskCancelled after `cancel()`.
 */
export function runAiTask(request: AiTaskRequest, api = defaultApi) {
  let settled = false;
  let cancelled = false;
  let text = "";
  const promise = new Promise<string>((resolve, reject) => {
    const settle = (finish: () => void) => {
      if (settled) return;
      settled = true;
      finish();
    };
    const onChunk = (chunk: ChatChunk) => {
      if (chunk.kind === "delta") text += chunk.text;
      else if (chunk.kind === "done") settle(() => resolve(text));
      else if (chunk.kind === "cancelled") settle(() => reject(new AiTaskCancelled()));
      else if (chunk.kind === "error") settle(() => reject(new Error(chunk.message)));
    };
    api.stream(request, onChunk).then(
      () =>
        setTimeout(
          () =>
            settle(() =>
              cancelled
                ? reject(new AiTaskCancelled())
                : text
                  ? resolve(text)
                  : reject(new Error("回答意外中断，请重试")),
            ),
          TERMINAL_GRACE_MS,
        ),
      (cause: unknown) => settle(() => reject(new Error(String(cause)))),
    );
  });
  return {
    promise,
    cancel() {
      cancelled = true;
      void api.cancel(request.requestId).catch(() => undefined);
    },
  };
}
