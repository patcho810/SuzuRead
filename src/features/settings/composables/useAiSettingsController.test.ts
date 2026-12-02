import { describe, expect, it, vi } from "vitest";
import type { AiService } from "../../../api/ai";
import { useAiSettingsController, type AiSettingsApi } from "./useAiSettingsController";

const first: AiService = {
  id: "default",
  name: "主力",
  baseUrl: "https://api.example.com/v1",
  model: "model-a",
  noAuth: false,
  contextChars: 32_000,
  hasApiKey: true,
};
const second: AiService = { ...first, id: "b", name: "小模型", model: "model-b" };
const ok = { ok: true, message: "ok", latencyMs: 12, httpStatus: 200, model: "model-a" };

function api(services: AiService[], overrides: Partial<AiSettingsApi> = {}): AiSettingsApi {
  return {
    list: vi.fn().mockResolvedValue(services),
    save: vi.fn().mockResolvedValue(first),
    remove: vi.fn().mockResolvedValue(undefined),
    test: vi.fn().mockResolvedValue(ok),
    getRoles: vi.fn().mockResolvedValue({ chat: "default", translate: "default", organize: "b" }),
    saveRoles: vi.fn(async (roles) => roles),
    ...overrides,
  };
}

describe("useAiSettingsController", () => {
  it("opens a new-service form only when nothing is configured", async () => {
    const empty = useAiSettingsController(api([]));
    await empty.load();
    expect(empty.draft.value?.id).toBeNull();

    const configured = useAiSettingsController(api([first]));
    await configured.load();
    expect(configured.draft.value).toBeNull();
  });

  it("edits a service without exposing its secret, and toggles closed", async () => {
    const controller = useAiSettingsController(api([first, second]));
    await controller.load();
    controller.edit(second);
    expect(controller.draft.value).toMatchObject({ id: "b", model: "model-b", apiKey: "" });
    expect(controller.hasApiKey.value).toBe(true);
    controller.edit(second);
    expect(controller.draft.value).toBeNull();
  });

  it("drops a test result that arrives after another form was opened", async () => {
    let finish: (value: typeof ok) => void = () => {};
    const controller = useAiSettingsController(
      api([first, second], {
        test: vi.fn(() => new Promise<typeof ok>((resolve) => (finish = resolve))),
      }),
    );
    await controller.load();
    controller.edit(first);
    const pending = controller.test();
    controller.edit(second);
    finish(ok);
    expect(await pending).toBe(false);
    expect(controller.testResult.value).toBeNull();
    expect(controller.testing.value).toBe(false);
  });

  it("saves one role and keeps the others", async () => {
    const saveRoles = vi.fn(async (roles) => roles);
    const controller = useAiSettingsController(api([first, second], { saveRoles }));
    await controller.load();
    await controller.setRole("translate", "b");
    expect(saveRoles).toHaveBeenCalledWith({
      chat: "default",
      translate: "b",
      organize: "b",
    });
    expect(controller.roles.value.translate).toBe("b");
  });

  it("two quick role changes both stick", async () => {
    const pending: (() => void)[] = [];
    const saveRoles = vi.fn(
      (roles) => new Promise<typeof roles>((resolve) => pending.push(() => resolve(roles))),
    );
    const controller = useAiSettingsController(api([first, second], { saveRoles }));
    await controller.load();
    const one = controller.setRole("chat", "b");
    const two = controller.setRole("translate", "b");
    await Promise.resolve();
    pending.shift()?.();
    await one;
    await Promise.resolve();
    pending.shift()?.();
    await two;
    expect(saveRoles).toHaveBeenLastCalledWith({ chat: "b", translate: "b", organize: "b" });
    expect(controller.roles.value).toEqual({ chat: "b", translate: "b", organize: "b" });
  });

  it("a save that returns after another form was opened leaves that form alone", async () => {
    let finish: (value: AiService) => void = () => {};
    const controller = useAiSettingsController(
      api([first, second], { save: vi.fn(() => new Promise<AiService>((r) => (finish = r))) }),
    );
    await controller.load();
    controller.edit(first);
    const saving = controller.save();
    controller.edit(second);
    controller.draft.value!.name = "正在改";
    finish(first);
    expect(await saving).toBe(true);
    expect(controller.draft.value).toMatchObject({ id: "b", name: "正在改" });
  });

  it("keeps failures in controller state for the section to render", async () => {
    const controller = useAiSettingsController(
      api([first], { save: vi.fn().mockRejectedValue(new Error("offline")) }),
    );
    await controller.load();
    controller.edit(first);

    expect(await controller.save()).toBe(false);
    expect(controller.error.value).toContain("offline");
    expect(controller.saving.value).toBe(false);
  });
});
