import { effectScope } from "vue";
import { describe, expect, it, vi } from "vitest";
import type { Chapter, Sentence } from "../../../types/srpkg";
import { AiTaskCancelled } from "../services/aiTask";
import { useAiDraft, type DraftItem } from "./useAiDraft";

function sentence(id: string, text: string): Sentence {
  return { id, text, tokens: [], translation: null, indent: false, line_start: true };
}

function setup(answers: (string | Error)[]) {
  let chapter: Chapter = {
    chapter_id: "c",
    blocks: [
      {
        id: "b",
        type: "paragraph",
        sentences: [sentence("s1", "一。"), sentence("s2", "二。"), sentence("s3", "三。")],
        image: null,
        translation: null,
        notes: [],
        gap_before: 0,
      },
    ],
  };
  const applied: { items: DraftItem[]; continues: boolean }[] = [];
  const requests: string[][] = [];
  const cancel = vi.fn();
  const scope = effectScope();
  const draft = scope.run(() =>
    useAiDraft({
      chapter: () => chapter,
      options: () => ({
        sourceLang: "ja",
        targetLang: "zh-CN",
        title: null,
        brief: "",
        glossary: [],
      }),
      apply(items, continues) {
        applied.push({ items, continues });
        // Mirror the session: written translations show up in the chapter.
        chapter = structuredClone(chapter);
        for (const item of items) {
          const target = chapter.blocks[0].sentences.find((s) => s.id === item.sentenceId)!;
          target.translation = { text: item.text, translator: "ai" };
        }
      },
      run: (request) => {
        if (request.kind === "draft") requests.push(request.sentences);
        const answer = answers.shift()!;
        return {
          promise: answer instanceof Error ? Promise.reject(answer) : Promise.resolve(answer),
          cancel,
        };
      },
    }),
  )!;
  return { draft, applied, requests, cancel, stop: () => scope.stop() };
}

const plan = { batches: [["s1", "s2"], ["s3"]], sentences: 3, chars: 6 };

describe("AI draft run", () => {
  it("writes each batch as it arrives and joins them into one undo step", async () => {
    const { draft, applied } = setup(["[1] 一\n[2] 二", "[1] 三"]);
    await draft.start(plan);
    expect(applied.map((entry) => entry.continues)).toEqual([false, true]);
    expect(applied[0].items).toEqual([
      { blockId: "b", sentenceId: "s1", text: "一" },
      { blockId: "b", sentenceId: "s2", text: "二" },
    ]);
    expect(draft.state).toMatchObject({ phase: "done", batch: 2, filled: 3, missing: 0 });
  });

  it("counts sentences the model skipped and keeps going", async () => {
    const { draft, applied } = setup(["[2] 二", "没有编号的回答"]);
    await draft.start(plan);
    expect(applied).toHaveLength(1);
    expect(draft.state).toMatchObject({ filled: 1, missing: 2, error: null });
  });

  it("keeps finished batches when a later one fails", async () => {
    const { draft, applied } = setup(["[1] 一\n[2] 二", new Error("HTTP 429")]);
    await draft.start(plan);
    expect(applied).toHaveLength(1);
    expect(draft.state).toMatchObject({ phase: "done", batch: 1, error: "HTTP 429" });
  });

  it("stops quietly when cancelled", async () => {
    const { draft, cancel } = setup([new AiTaskCancelled()]);
    const running = draft.start(plan);
    draft.stop();
    await running;
    expect(cancel).toHaveBeenCalled();
    expect(draft.state).toMatchObject({ phase: "done", stopped: true, error: null, filled: 0 });
  });
});
