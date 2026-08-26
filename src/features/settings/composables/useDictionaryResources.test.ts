import { describe, expect, it, vi } from "vitest";
import type { DictionaryResource } from "../../../api/dictionary";
import { useDictionaryResources, type DictionaryResourcesApi } from "./useDictionaryResources";

const resource: DictionaryResource = {
  id: "ja-ipadic",
  kind: "tokenizer",
  language: "ja",
  displayName: "IPAdic",
  engine: "lindera-ipadic",
  version: "1",
  archiveUrl: "https://github.com/example/archive.zip",
  archiveSha256: "a".repeat(64),
  archiveBytes: 10,
  installedBytes: 20,
  licenseName: "License",
  licenseUrl: "https://github.com/example/license",
  installed: null,
  updateAvailable: false,
};

function api(overrides: Partial<DictionaryResourcesApi> = {}): DictionaryResourcesApi {
  return {
    list: vi.fn().mockResolvedValue([resource]),
    refresh: vi.fn().mockResolvedValue([resource]),
    install: vi.fn().mockResolvedValue(resource),
    cancel: vi.fn().mockResolvedValue(true),
    remove: vi.fn().mockResolvedValue(undefined),
    onProgress: vi.fn().mockResolvedValue(vi.fn()),
    ...overrides,
  };
}

describe("useDictionaryResources", () => {
  it("owns progress subscription and releases it on dispose", async () => {
    const unlisten = vi.fn();
    let emitProgress: Parameters<DictionaryResourcesApi["onProgress"]>[0] | undefined;
    const controller = useDictionaryResources(
      api({
        onProgress: vi.fn(async (handler) => {
          emitProgress = handler;
          return unlisten;
        }),
      }),
    );

    await controller.initialize();
    emitProgress?.({
      dictionaryId: resource.id,
      phase: "downloading",
      downloadedBytes: 5,
      totalBytes: 10,
    });
    expect(controller.progress.value[resource.id]?.downloadedBytes).toBe(5);

    controller.dispose();
    expect(unlisten).toHaveBeenCalledOnce();
  });

  it("clears task state after installation", async () => {
    const controller = useDictionaryResources(api());
    const outcome = await controller.install(resource);

    expect(outcome).toBe("installed");
    expect(controller.busy.value.has(resource.id)).toBe(false);
    expect(controller.progress.value[resource.id]).toBeUndefined();
  });

  it("treats backend cancellation as an expected outcome", async () => {
    const controller = useDictionaryResources(
      api({ install: vi.fn().mockRejectedValue("dictionary installation cancelled") }),
    );

    await expect(controller.install(resource)).resolves.toBe("cancelled");
  });
});
