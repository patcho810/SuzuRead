import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import { useAppCommandsStore } from "./appCommands";

describe("one-shot application commands", () => {
  beforeEach(() => setActivePinia(createPinia()));

  it("issues and consumes import commands exactly once", () => {
    const store = useAppCommandsStore();
    store.issue("import-books");
    const command = store.pending;
    expect(command?.type).toBe("import-books");
    store.consume((command?.id ?? 0) + 1);
    expect(store.pending).toEqual(command);
    store.consume(command?.id ?? 0);
    expect(store.pending).toBeNull();
  });
});
