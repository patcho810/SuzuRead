import { describe, expect, it } from "vitest";
import type { DictionaryInstallProgress, DictionaryResource } from "../../api/dictionary";
import { formatBytes, progressPercent, resourceAction } from "./dictionaryView";

const base: DictionaryResource = {
  id: "ja-ipadic",
  kind: "tokenizer",
  language: "ja",
  displayName: "日本語 IPAdic",
  engine: "lindera-ipadic",
  version: "2",
  archiveUrl: "https://github.com/example/archive.zip",
  archiveSha256: "a".repeat(64),
  archiveBytes: 100,
  installedBytes: 200,
  licenseName: "IPAdic License",
  licenseUrl: "https://github.com/example/license",
  installed: null,
  updateAvailable: false,
};

const downloading: DictionaryInstallProgress = {
  dictionaryId: "ja-ipadic",
  phase: "downloading",
  downloadedBytes: 25,
  totalBytes: 100,
};

describe("dictionary settings state", () => {
  it("selects the command for each lifecycle state", () => {
    expect(resourceAction(base, undefined)).toBe("install");
    expect(resourceAction(base, downloading)).toBe("cancel");
    const installed: DictionaryResource = {
      ...base,
      installed: {
        dictionaryId: "ja-ipadic",
        resourceKind: "tokenizer",
        language: "ja",
        engine: "lindera-ipadic",
        version: "2",
        sha256: "a".repeat(64),
        sizeBytes: 200,
        installedAt: "2026-07-18T00:00:00Z",
      },
    };
    expect(resourceAction(installed, undefined)).toBe("none");
    expect(resourceAction({ ...installed, updateAvailable: true }, undefined)).toBe("update");
  });

  it("formats sizes and download progress deterministically", () => {
    expect(formatBytes(512)).toBe("1 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
    expect(progressPercent(downloading)).toBe(25);
    expect(progressPercent({ ...downloading, phase: "verifying" })).toBe(96);
    expect(progressPercent({ ...downloading, phase: "complete" })).toBe(100);
  });
});
