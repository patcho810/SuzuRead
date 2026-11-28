import { onScopeDispose, reactive } from "vue";
import type { DraftTaskRequest } from "../../../api/ai";
import type { Chapter } from "../../../types/srpkg";
import { newRequestId } from "../../assistant/model/chatRequest";
import { draftRequest, draftResults, type DraftPlan } from "../model/draftPlan";
import { AiTaskCancelled, runAiTask } from "../services/aiTask";

export interface DraftItem {
  blockId: string;
  sentenceId: string;
  text: string;
}

interface DraftDeps {
  chapter: () => Chapter | null;
  /** Book-level request fields, read when each batch is sent. */
  options: () => Omit<DraftTaskRequest, "kind" | "requestId" | "context" | "sentences">;
  /** Write one batch; `continues` joins it to the undo step of the batches before it. */
  apply: (items: DraftItem[], continues: boolean) => void;
  run?: typeof runAiTask;
}

/**
 * Generates a draft batch by batch. Each batch is written as soon as it arrives, so
 * stopping (or a failure) keeps what was done, and the whole run is one undo step.
 */
export function useAiDraft(deps: DraftDeps) {
  const state = reactive({
    phase: "idle" as "idle" | "running" | "done",
    batch: 0,
    batches: 0,
    filled: 0,
    /** Sentences the model did not answer; they stay untranslated. */
    missing: 0,
    stopped: false,
    error: null as string | null,
  });
  let active: { cancel(): void } | null = null;

  async function start(plan: DraftPlan) {
    if (state.phase === "running") return;
    Object.assign(state, {
      phase: "running",
      batch: 0,
      batches: plan.batches.length,
      filled: 0,
      missing: 0,
      stopped: false,
      error: null,
    });
    let written = false;
    try {
      for (const batch of plan.batches) {
        if (state.stopped) break;
        const chapter = deps.chapter();
        if (!chapter) break;
        const task = (deps.run ?? runAiTask)(
          draftRequest(chapter, batch, { requestId: newRequestId(), ...deps.options() }),
        );
        active = task;
        const answer = await task.promise;
        active = null;
        const { items, missing } = draftResults(batch, answer);
        // Only fill sentences that still exist and are still untranslated.
        const open = new Map(
          (deps.chapter()?.blocks ?? []).flatMap((block) =>
            block.sentences
              .filter((sentence) => !sentence.translation?.text.trim())
              .map((sentence) => [sentence.id, block.id] as const),
          ),
        );
        const fill = items.flatMap((item) =>
          open.has(item.sentenceId) ? [{ ...item, blockId: open.get(item.sentenceId)! }] : [],
        );
        if (fill.length) {
          deps.apply(fill, written);
          written = true;
        }
        state.batch += 1;
        state.filled += fill.length;
        state.missing += missing;
      }
    } catch (cause) {
      if (!(cause instanceof AiTaskCancelled))
        state.error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      active = null;
      state.phase = "done";
    }
  }

  function stop() {
    state.stopped = true;
    active?.cancel();
  }

  onScopeDispose(stop);
  return { state, start, stop, reset: () => (state.phase = "idle") };
}
