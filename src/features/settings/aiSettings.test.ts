import { describe, expect, it } from "vitest";
import { draftOf, isServiceDraftReady, newServiceDraft, toServiceInput } from "./aiSettings";

const filled = { ...newServiceDraft(), baseUrl: "https://example.com/v1", model: "m" };

describe("AI service form", () => {
  it("normalizes fields and uses null to preserve an existing key", () => {
    expect(
      toServiceInput({
        ...filled,
        id: "default",
        name: "  主力  ",
        baseUrl: "  https://example.com/v1/  ",
        model: "  reader-model  ",
        apiKey: "   ",
      }),
    ).toEqual({
      id: "default",
      name: "主力",
      baseUrl: "https://example.com/v1/",
      model: "reader-model",
      noAuth: false,
      contextChars: 32_000,
      apiKey: null,
    });
  });

  it("never submits a typed key when no-auth mode is enabled", () => {
    expect(
      toServiceInput({ ...filled, noAuth: true, apiKey: "should-not-leave-the-form" }).apiKey,
    ).toBeNull();
  });

  it("requires endpoint, model and a context length in range", () => {
    expect(isServiceDraftReady(filled)).toBe(true);
    expect(isServiceDraftReady({ ...filled, baseUrl: " " })).toBe(false);
    for (const contextChars of [null, 7_999, 400_001]) {
      expect(isServiceDraftReady({ ...filled, contextChars })).toBe(false);
    }
  });

  it("never carries a key into the draft of a saved service", () => {
    const draft = draftOf({
      id: "a",
      name: "n",
      baseUrl: "u",
      model: "m",
      noAuth: false,
      contextChars: 8_000,
      hasApiKey: true,
    });
    expect(draft.apiKey).toBe("");
    expect(draft).not.toHaveProperty("hasApiKey");
  });
});
