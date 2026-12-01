import { describe, expect, it } from "vitest";
import { aiStatusMeta, isAiSettingsReady, toAiSettingsInput } from "./aiSettings";

describe("AI settings form", () => {
  it("normalizes fields and uses null to preserve an existing key", () => {
    expect(
      toAiSettingsInput({
        baseUrl: "  https://example.com/v1/  ",
        model: "  reader-model  ",
        noAuth: false,
        apiKey: "   ",
      }),
    ).toEqual({
      baseUrl: "https://example.com/v1/",
      model: "reader-model",
      noAuth: false,
      apiKey: null,
    });
  });

  it("never submits a typed key when no-auth mode is enabled", () => {
    expect(
      toAiSettingsInput({
        baseUrl: "http://127.0.0.1:11434/v1",
        model: "qwen3",
        noAuth: true,
        apiKey: "should-not-leave-the-form",
      }).apiKey,
    ).toBeNull();
  });

  it("requires both endpoint and model and exposes deterministic status labels", () => {
    expect(
      isAiSettingsReady({
        baseUrl: "https://example.com/v1",
        model: "m",
        noAuth: true,
        apiKey: "",
      }),
    ).toBe(true);
    expect(isAiSettingsReady({ baseUrl: "", model: "m", noAuth: true, apiKey: "" })).toBe(false);
    expect(aiStatusMeta("success")).toEqual({ label: "连接正常", type: "success" });
    expect(aiStatusMeta("error")).toEqual({ label: "测试失败", type: "error" });
  });
});
