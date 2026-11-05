import { onScopeDispose, ref, toRaw, watch } from "vue";
import { cancelAiChat, type ChatContext } from "../../api/ai";
import { loadWorkflow, saveWorkflow, streamWorkflow } from "../../api/workflows";
import type { Chapter } from "../../types/srpkg";
import type { EditorState } from "../../types/editor";
import {
  createWorkflow,
  restoredWorkflow,
  type WorkflowJob,
  type WorkflowTask,
} from "./model/jobs";
import {
  applyProposal,
  parseProposal,
  type ProposalEdit,
  type WorkflowKind,
} from "./model/proposals";
import { collectWorkflowResult, type WorkflowStream } from "./streamResult";

interface WorkflowOptions {
  projectId: () => string;
  chapterFile: () => string;
  chapter: () => Chapter;
  editor: () => EditorState;
  context: () => ChatContext;
  accept: (blockId: string, expectedBlock: string, edits: ProposalEdit[]) => void;
  flushContent: () => Promise<void>;
}

export interface WorkflowServices extends WorkflowStream {
  load: typeof loadWorkflow;
  save: typeof saveWorkflow;
}
const defaultServices: WorkflowServices = {
  load: loadWorkflow,
  save: saveWorkflow,
  send: streamWorkflow,
  cancel: cancelAiChat,
  terminalGraceMs: 1500,
};
interface WorkflowOwner {
  project: string;
  chapter: string;
}
interface ActiveRun {
  controller: AbortController;
  completion: Promise<void>;
}

/** Owns queue state and checkpoints; streaming and proposal validation remain separate. */
export function useEditorialWorkflow(options: WorkflowOptions, services = defaultServices) {
  const job = ref<WorkflowJob | null>(null);
  const running = ref(false);
  const loading = ref(true);
  const error = ref<string | null>(null);
  const receivedCharacters = ref(0);
  let generation = 0;
  let activeRun: ActiveRun | null = null;
  let writes = Promise.resolve();
  const owner = (): WorkflowOwner => ({
    project: options.projectId(),
    chapter: options.chapterFile(),
  });
  const busy = () => running.value || loading.value || activeRun !== null;

  function checkpoint(current: WorkflowJob, target: WorkflowOwner) {
    const snapshot = structuredClone(toRaw(current));
    writes = writes
      .catch(() => undefined)
      .then(() => services.save(target.project, target.chapter, snapshot));
    return writes;
  }

  async function stop() {
    const current = activeRun;
    current?.controller.abort();
    await current?.completion;
  }

  watch(
    () => [options.projectId(), options.chapterFile()],
    async () => {
      const version = ++generation;
      const target = owner();
      loading.value = true;
      job.value = null;
      error.value = null;
      receivedCharacters.value = 0;
      await stop();
      if (version !== generation) return;
      try {
        await writes.catch(() => undefined);
        const saved = await services.load(target.project, target.chapter);
        if (version === generation) {
          job.value = restoredWorkflow(saved);
          if (saved != null && !job.value) error.value = "任务记录格式无效，请重新准备任务。";
        }
      } catch (cause) {
        if (version === generation) error.value = String(cause);
      } finally {
        if (version === generation) loading.value = false;
      }
    },
    { immediate: true, flush: "sync" },
  );

  async function prepare(kind: WorkflowKind, instructions: string, blockId: string | null) {
    if (busy()) return;
    const version = generation,
      target = owner();
    loading.value = true;
    error.value = null;
    try {
      await options.flushContent();
      if (version !== generation) return;
      job.value = createWorkflow(
        toRaw(options.chapter()),
        toRaw(options.editor()),
        kind,
        instructions,
        blockId,
      );
      await checkpoint(job.value, target);
    } catch (cause) {
      if (version === generation) error.value = String(cause);
    } finally {
      if (version === generation) loading.value = false;
    }
  }

  async function execute(
    current: WorkflowJob,
    target: WorkflowOwner,
    version: number,
    signal: AbortSignal,
  ) {
    const interrupted = () => signal.aborted || version !== generation;
    try {
      await options.flushContent();
      if (interrupted()) return;
      for (const task of current.tasks) {
        if (interrupted()) break;
        if (task.status !== "pending") continue;
        task.status = "running";
        try {
          await checkpoint(current, target);
          if (interrupted()) break;
          const context = options.context();
          receivedCharacters.value = 0;
          const answer = await collectWorkflowResult(
            services,
            {
              requestId: `workflow-${crypto.randomUUID()}`,
              kind: current.kind,
              instructions: current.instructions,
              sourceLang: context.sourceLang,
              targetLang: context.targetLang,
              block: task.input,
              glossary: context.glossary,
            },
            signal,
            (characters) => {
              if (!interrupted()) receivedCharacters.value = characters;
            },
          );
          if (interrupted()) break;
          const edits = parseProposal(answer, task.input, current.kind, task.id);
          applyProposal(
            options.chapter(),
            options.editor(),
            task.blockId,
            task.expectedBlock,
            edits,
          );
          task.edits = edits;
          task.status = "ready";
          task.error = null;
        } catch (cause) {
          // Storage failures before a request must stop the queue, too.
          task.status = interrupted() ? "pending" : "error";
          task.error = String(cause);
        } finally {
          if (task.status === "running") {
            task.status = "pending";
            task.error = "处理已中断，可继续。";
          }
          await checkpoint(current, target);
        }
        if (task.status === "error") break;
      }
    } catch (cause) {
      if (version === generation) error.value = `保存工作流进度失败，已暂停：${String(cause)}`;
    }
  }

  async function run() {
    if (busy() || !job.value) return;
    const version = generation;
    const current: ActiveRun = { controller: new AbortController(), completion: Promise.resolve() };
    activeRun = current;
    running.value = true;
    error.value = null;
    current.completion = execute(job.value, owner(), version, current.controller.signal);
    try {
      await current.completion;
    } finally {
      if (activeRun === current) {
        activeRun = null;
        running.value = false;
      }
    }
  }

  function ownsTask(task: WorkflowTask) {
    return !busy() && job.value?.tasks.includes(task);
  }

  async function retry(task: WorkflowTask) {
    if (!ownsTask(task) || !job.value) return;
    const version = generation,
      target = owner();
    const block = options.chapter().blocks.find((item) => item.id === task.blockId);
    if (!block) return;
    const replacement = createWorkflow(
      toRaw(options.chapter()),
      toRaw(options.editor()),
      job.value.kind,
      job.value.instructions,
      block.id,
    ).tasks[0];
    if (!replacement) {
      task.error = "没有可处理的内容，人工译文与已确认译文受到保护。";
      return;
    }
    loading.value = true;
    error.value = null;
    try {
      Object.assign(task, replacement);
      await checkpoint(job.value, target);
    } catch (cause) {
      if (version === generation) error.value = `保存失败，未发起请求：${String(cause)}`;
      return;
    } finally {
      if (version === generation) loading.value = false;
    }
    if (version === generation) await run();
  }

  async function saveProgress() {
    if (busy() || !job.value) return;
    const version = generation,
      target = owner(),
      current = job.value;
    loading.value = true;
    error.value = null;
    try {
      await options.flushContent();
      await checkpoint(current, target);
    } catch (cause) {
      if (version === generation) error.value = `保存失败，请再次保存：${String(cause)}`;
    } finally {
      if (version === generation) loading.value = false;
    }
  }

  async function accept(task: WorkflowTask) {
    if (!ownsTask(task) || task.status !== "ready") return;
    try {
      options.accept(task.blockId, task.expectedBlock, toRaw(task.edits));
      // Apply once. A failed disk write can be retried without applying the edit again.
      task.status = "accepted";
      await saveProgress();
    } catch (cause) {
      error.value = String(cause);
    }
  }

  async function reject(task: WorkflowTask) {
    if (!ownsTask(task) || task.status !== "ready") return;
    task.status = "rejected";
    await saveProgress();
  }

  onScopeDispose(() => {
    generation++;
    void stop();
  });
  return {
    job,
    running,
    loading,
    error,
    receivedCharacters,
    prepare,
    run,
    stop,
    retry,
    accept,
    reject,
    saveProgress,
  };
}
