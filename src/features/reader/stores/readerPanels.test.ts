import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it } from "vitest";
import { useReaderPanelsStore } from "./readerPanels";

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

describe("reader panel preferences", () => {
  beforeEach(() => {
    Object.defineProperty(globalThis, "localStorage", {
      value: new MemoryStorage(),
      configurable: true,
    });
    setActivePinia(createPinia());
  });

  it("clamps the panel width and persists the panel preferences", async () => {
    const store = useReaderPanelsStore();
    store.setAiWidth(900);
    await nextTick();
    expect(store.prefs.aiWidth).toBe(520);
    expect(JSON.parse(localStorage.getItem("suzuread.reader.panels") ?? "{}")).toMatchObject({
      aiWidth: 520,
    });
  });

  it("keeps the AI open preference independent from its width", () => {
    const store = useReaderPanelsStore();
    store.prefs.aiOpen = false;
    store.setAiWidth(300);
    expect(store.prefs).toMatchObject({ aiOpen: false, aiWidth: 300 });
  });
});
