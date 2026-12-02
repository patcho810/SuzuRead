import { describe, expect, it } from "vitest";
import { diffTranslation, extractSuggestion, type DiffPart } from "./suggestion";

const side = (parts: DiffPart[], drop: DiffPart["kind"]) =>
  parts
    .filter((part) => part.kind !== drop)
    .map((part) => part.text)
    .join("");

describe("extractSuggestion", () => {
  it("takes the translation from a first line labelled 【译文】", () => {
    expect(extractSuggestion("【译文】穿过县界长长的隧道，便是雪国。\n\n改了地名。")).toBe(
      "穿过县界长长的隧道，便是雪国。",
    );
    expect(extractSuggestion("\n**【译文】**：穿过隧道，便是雪国。")).toBe("穿过隧道，便是雪国。");
    expect(extractSuggestion("> 【译文】 穿过隧道。")).toBe("穿过隧道。");
  });

  it("takes the next line when the label stands alone", () => {
    expect(extractSuggestion("**【译文】**\n穿过隧道，便是雪国。\n说明")).toBe(
      "穿过隧道，便是雪国。",
    );
  });

  it("ignores answers that do not start with the label", () => {
    expect(extractSuggestion("这句话的主语是岛村。\n【译文】穿过隧道。")).toBeNull();
    expect(extractSuggestion("【译文】")).toBeNull();
    expect(extractSuggestion("")).toBeNull();
  });
});

describe("diffTranslation", () => {
  it("rebuilds both texts from the parts", () => {
    const before = "穿过县界长长的隧道，便是雪国。";
    const after = "穿过县境上长长的隧道，就是雪国了。";
    const parts = diffTranslation(before, after, "zh-CN");

    expect(side(parts, "ins")).toBe(before);
    expect(side(parts, "del")).toBe(after);
    expect(parts.some((part) => part.kind === "same" && part.text.includes("长长的隧道"))).toBe(
      true,
    );
  });

  it("merges scattered character changes into readable runs", () => {
    const parts = diffTranslation(
      "他慢慢地走进了那间昏暗的屋子。",
      "她缓缓步入那间幽暗的房间。",
      "zh",
    );
    // Without cleanup the shared 了 / 地 and the like would split the first run into shards.
    const marked = parts
      .map((part) =>
        part.kind === "same"
          ? part.text
          : part.kind === "del"
            ? `[-${part.text}]`
            : `[+${part.text}]`,
      )
      .join("");
    expect(marked).toBe("[-他慢慢地走进了][+她缓缓步入]那间[-昏][+幽]暗的[-屋子][+房间]。");
  });

  it("shows the whole suggestion as new when there is no translation", () => {
    expect(diffTranslation("", "穿过隧道。", "zh-CN")).toEqual([
      { kind: "ins", text: "穿过隧道。" },
    ]);
  });

  it("compares whole words in languages written with spaces", () => {
    const parts = diffTranslation("He walked to the old store.", "He ran to the old shop.", "en");

    expect(side(parts, "ins")).toBe("He walked to the old store.");
    expect(side(parts, "del")).toBe("He ran to the old shop.");
    const changed = parts.filter((part) => part.kind !== "same").map((part) => part.text.trim());
    expect(changed).toEqual(["walked", "ran", "store", "shop"]);
  });

  it("reports no changes for an identical suggestion", () => {
    expect(diffTranslation("雪国。", "雪国。", "zh")).toEqual([{ kind: "same", text: "雪国。" }]);
  });
});
