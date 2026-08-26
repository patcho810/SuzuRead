import { nextTick } from "vue";
import { describe, expect, it, vi } from "vitest";
import type { AiSettings } from "../../../api/ai";
import { useAiSettingsController, type AiSettingsApi } from "./useAiSettingsController";

const configured: AiSettings = {
  baseUrl: "https://api.example.com/v1",
  model: "model-a",
  noAuth: false,
  hasApiKey: true,
};

function api(overrides: Partial<AiSettingsApi> = {}): AiSettingsApi {
  return {
    get: vi.fn().mockResolvedValue(configured),
    save: vi.fn().mockResolvedValue(configured),
    test: vi.fn().mockResolvedValue({
      ok: true,
      message: "ok",
      latencyMs: 12,
      httpStatus: 200,
      model: "model-a",
    }),
    ...overrides,
  };
}

describe("useAiSettingsController", () => {
  it("loads settings without exposing the saved secret", async () => {
    const controller = useAiSettingsController(api());
    await controller.load();

    expect(controller.draft.value).toEqual({
      baseUrl: configured.baseUrl,
      model: configured.model,
      noAuth: false,
      apiKey: "",
    });
    expect(controller.hasApiKey.value).toBe(true);
    expect(controller.status.value.label).toBe("未验证");
  });

  it("marks a tested draft unverified after it changes", async () => {
    const controller = useAiSettingsController(api());
    await controller.load();
    await controller.test();
    expect(controller.status.value.label).toBe("连接正常");

    controller.draft.value.model = "model-b";
    controller.markUnverified();
    await nextTick();

    expect(controller.testResult.value).toBeNull();
    expect(controller.status.value.label).toBe("未验证");
  });

  it("keeps failures in controller state for the section to render", async () => {
    const controller = useAiSettingsController(
      api({ save: vi.fn().mockRejectedValue(new Error("offline")) }),
    );
    await controller.load();

    expect(await controller.save()).toBe(false);
    expect(controller.error.value).toContain("offline");
    expect(controller.saving.value).toBe(false);
  });
});
