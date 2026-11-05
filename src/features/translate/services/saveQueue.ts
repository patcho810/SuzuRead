/**
 * 将高频编辑合并为串行保存。
 * 保存执行期间再次请求时只追加一次重跑，并由重跑读取调用方的最新状态。
 */
export function createSaveQueue(task: () => Promise<void>, delayMs: number) {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let scheduled = false;
  let running: Promise<void> | null = null;
  let rerun = false;

  function clearTimer() {
    if (timer) clearTimeout(timer);
    timer = null;
  }

  function schedule() {
    clearTimer();
    // A running write has already passed the debounce window. Drain edits made
    // during that write before resolving flush(), so navigation cannot lose them.
    if (running) {
      rerun = true;
      return;
    }
    scheduled = true;
    timer = setTimeout(() => void runNow(), delayMs);
  }

  async function runNow(): Promise<void> {
    clearTimer();
    scheduled = false;
    if (running) {
      rerun = true;
      return running;
    }

    running = (async () => {
      do {
        rerun = false;
        await task();
      } while (rerun);
    })();

    try {
      await running;
    } finally {
      running = null;
    }
  }

  async function flush() {
    if (scheduled) await runNow();
    else if (running) await running;
  }

  function cancel() {
    clearTimer();
    scheduled = false;
    rerun = false;
  }

  return { schedule, runNow, flush, cancel };
}
