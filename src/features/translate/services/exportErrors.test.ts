import { describe, expect, it } from "vitest";
import { parseExportIssues } from "./exportErrors";

describe("parseExportIssues", () => {
  it("extracts validation issues from the backend error payload", () => {
    const issues = [
      {
        chapterFile: "content/ch01.json",
        blockId: "b1",
        sentenceId: "s1",
        code: "empty_translation",
        message: "译文为空",
      },
    ];

    expect(parseExportIssues(`导出校验未通过：${JSON.stringify(issues)}`)).toEqual(issues);
  });

  it("leaves unrelated errors untouched", () => {
    expect(parseExportIssues(new Error("permission denied"))).toBeNull();
    expect(parseExportIssues("broken [payload")).toBeNull();
  });
});
