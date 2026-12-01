import { describe, expect, it } from "vitest";
import { computed, reactive } from "vue";
import type { Block } from "../../../types/srpkg";
import { withoutTokens } from "./withoutTokens";

describe("withoutTokens", () => {
  it("hides tokens and does not rebuild when a translation changes", () => {
    const block = reactive({
      id: "b",
      type: "paragraph",
      sentences: [{ id: "s", text: "原文", tokens: [{ s: 0, e: 1 }], translation: null }],
    }) as unknown as Block;
    let builds = 0;
    const view = computed(() => {
      builds++;
      return withoutTokens(block);
    });
    expect(view.value.sentences[0].tokens).toEqual([]);
    block.sentences[0].translation = { text: "译", translator: "human" };
    expect(view.value.sentences[0].translation?.text).toBe("译");
    expect(builds).toBe(1);
    expect(block.sentences[0].tokens).toHaveLength(1);
  });
});
