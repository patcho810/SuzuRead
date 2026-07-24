import { describe, expect, it, vi } from "vitest";
import { createWindowControls, type WindowControlTarget } from "./windowControls";

function target(): WindowControlTarget {
  return {
    minimize: vi.fn().mockResolvedValue(undefined),
    toggleMaximize: vi.fn().mockResolvedValue(undefined),
    isMaximized: vi.fn().mockResolvedValue(true),
    close: vi.fn().mockResolvedValue(undefined),
  };
}

describe("window controls", () => {
  it("delegates minimize and close to the Tauri window adapter", async () => {
    const adapter = target();
    const controls = createWindowControls(adapter);
    await controls.minimize();
    await controls.close();
    expect(adapter.minimize).toHaveBeenCalledOnce();
    expect(adapter.close).toHaveBeenCalledOnce();
  });

  it("refreshes maximized state after toggling", async () => {
    const adapter = target();
    const controls = createWindowControls(adapter);
    await expect(controls.toggleMaximize()).resolves.toBe(true);
    expect(adapter.toggleMaximize).toHaveBeenCalledOnce();
    expect(adapter.isMaximized).toHaveBeenCalledOnce();
  });
});
