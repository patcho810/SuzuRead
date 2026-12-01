import { describe, it, expect, vi } from "vitest";
import type { LookupWordResult } from "../../../api/dictionary";
import { useManualDictionary } from "./useManualDictionary";

describe("manual dictionary", () => {
  it("separates missing, unsupported, absent and failed queries without sentence data", async () => {
    const api = vi
      .fn()
      .mockResolvedValueOnce({ status: "missing_dictionary", language: "en", kind: "lexicon" })
      .mockResolvedValueOnce({ status: "unsupported_language", language: "fr" })
      .mockResolvedValueOnce({ status: "not_found" })
      .mockRejectedValueOnce(new Error("read failed"));
    const query = useManualDictionary(api);
    for (const expected of ["missing_dictionary", "unsupported_language", "not_found", "error"]) {
      await query.lookup("en", "zh-CN", "  word  ");
      expect(query.status.value).toBe(expected);
    }
    expect(api).toHaveBeenCalledWith({
      language: "en",
      preferredGlossLanguage: "zh-CN",
      surface: "word",
      lemma: null,
      phonetic: null,
    });
    expect(query.error.value).toContain("read failed");
    await query.lookup("en", "zh-CN", " ");
    expect(query.status.value).toBe("idle");
    expect(api).toHaveBeenCalledTimes(4);
  });
  it("ignores obsolete responses after another query or clear", async () => {
    let finish!: (result: LookupWordResult) => void;
    const api = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<LookupWordResult>((resolve) => {
            finish = resolve;
          }),
      )
      .mockResolvedValue({ status: "not_found" });
    const query = useManualDictionary(api);
    const old = query.lookup("ja", "en", "old");
    await query.lookup("en", "zh", "new");
    finish({ status: "ok", source: "JMdict", entries: [] });
    await old;
    expect(query.status.value).toBe("not_found");
    const pending = query.lookup("ja", "en", "another");
    query.clear();
    await pending;
    expect(query.status.value).toBe("idle");
  });
});
