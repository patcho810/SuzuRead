import { describe, expect, it, vi } from "vitest";
import { createSaveQueue } from "./saveQueue";

describe("createSaveQueue", () => {
  it("debounces scheduled saves", async () => {
    vi.useFakeTimers();
    const task = vi.fn().mockResolvedValue(undefined);
    const queue = createSaveQueue(task, 800);

    queue.schedule();
    queue.schedule();
    await vi.advanceTimersByTimeAsync(800);

    expect(task).toHaveBeenCalledOnce();
    vi.useRealTimers();
  });

  it("coalesces requests made while saving into one follow-up", async () => {
    let release: (() => void) | undefined;
    const task = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          release = resolve;
        }),
    );
    const queue = createSaveQueue(task, 800);

    const first = queue.runNow();
    const second = queue.runNow();
    expect(task).toHaveBeenCalledOnce();
    release?.();
    await Promise.resolve();
    expect(task).toHaveBeenCalledTimes(2);
    release?.();
    await Promise.all([first, second]);
  });
});
