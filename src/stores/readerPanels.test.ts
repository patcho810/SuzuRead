import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it } from "vitest";
import { useReaderPanelsStore } from "./readerPanels";

class MemoryStorage implements Storage {
  private values = new Map<string, string>();
  get length() { return this.values.size; }
  clear() { this.values.clear(); }
  getItem(key: string) { return this.values.get(key) ?? null; }
  key(index: number) { return [...this.values.keys()][index] ?? null; }
  removeItem(key: string) { this.values.delete(key); }
  setItem(key: string, value: string) { this.values.set(key, value); }
}

describe("reader panel preferences", () => {
  beforeEach(() => {
    Object.defineProperty(globalThis, "localStorage", {
      value: new MemoryStorage(),
      configurable: true,
    });
    setActivePinia(createPinia());
  });

  it("clamps the split ratio and persists panel switches", async () => {
    const store = useReaderPanelsStore();
    store.setRatio(90);
    store.setAiWidth(900);
    store.prefs.dictionaryOpen = false;
    await nextTick();
    expect(store.prefs.aiRatio).toBe(75);
    expect(JSON.parse(localStorage.getItem("suzuread.reader.panels") ?? "{}")).toMatchObject({
      dictionaryOpen: false,
      aiRatio: 75,
      aiWidth: 520,
    });
  });

  it("opens the dictionary without changing the AI preference", () => {
    const store = useReaderPanelsStore();
    store.prefs.aiOpen = false;
    store.prefs.dictionaryOpen = false;
    store.openDictionary();
    expect(store.prefs).toMatchObject({ aiOpen: false, dictionaryOpen: true });
  });
});
