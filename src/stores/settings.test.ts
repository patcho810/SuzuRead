import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it } from "vitest";
import { useSettingsStore } from "./settings";

class MemoryStorage implements Storage {
  private values = new Map<string, string>();
  get length() {
    return this.values.size;
  }
  clear() {
    this.values.clear();
  }
  getItem(key: string) {
    return this.values.get(key) ?? null;
  }
  key(index: number) {
    return [...this.values.keys()][index] ?? null;
  }
  removeItem(key: string) {
    this.values.delete(key);
  }
  setItem(key: string, value: string) {
    this.values.set(key, value);
  }
}

describe("theme persistence", () => {
  beforeEach(() => {
    Object.defineProperty(globalThis, "localStorage", {
      value: new MemoryStorage(),
      configurable: true,
    });
    setActivePinia(createPinia());
  });

  it("persists the existing light and dark setting values", async () => {
    const store = useSettingsStore();
    store.theme = "light";
    await nextTick();
    expect(localStorage.getItem("suzuread.settings.theme")).toBe("light");
    store.toggleTheme();
    await nextTick();
    expect(store.theme).toBe("dark");
    expect(localStorage.getItem("suzuread.settings.theme")).toBe("dark");
  });
});
