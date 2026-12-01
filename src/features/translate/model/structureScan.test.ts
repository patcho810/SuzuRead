import { describe, expect, it } from "vitest";
import type { ChapterLine } from "./lineEdits";
import {
  choicesToActions,
  detectMarkdown,
  headingCandidates,
  labelledProposals,
  structureRequest,
  type LineChoice,
} from "./structureScan";

function line(id: string, text: string, extra: Partial<ChapterLine> = {}): ChapterLine {
  return {
    id,
    blockId: `b-${id}`,
    blockType: "paragraph",
    alone: true,
    text,
    annotated: false,
    ...extra,
  };
}

describe("detectMarkdown", () => {
  const proposals = detectMarkdown([
    line("a", "# 彼女と部屋"),
    line("b", "### 第1页"),
    line("c", "<!-- [第1页 表紙] -->"),
    line("d", "> **底本**：`本.pdf`（全157ページ）"),
    line("e", "普通の**強調**がある文。"),
    line("f", "普通の文。"),
    line("g", "# 注釈つき", { annotated: true }),
    line("h", ">"),
  ]);
  const byId = new Map(proposals.map((p) => [p.lineId, p]));

  it("recognises headings with their level", () => {
    expect(byId.get("a")).toMatchObject({ cleaned: "彼女と部屋", level: 1, suggestion: "heading" });
    expect(byId.get("b")).toMatchObject({ cleaned: "第1页", level: 3, group: "md-heading" });
  });

  it("suggests deleting comments and lines with nothing left", () => {
    expect(byId.get("c")).toMatchObject({ group: "md-comment", suggestion: "delete" });
    expect(byId.get("h")).toMatchObject({ cleaned: "", suggestion: "delete" });
  });

  it("strips quote and inline marks but keeps the text as body", () => {
    expect(byId.get("d")).toMatchObject({
      cleaned: "底本：本.pdf（全157ページ）",
      suggestion: "body",
    });
    expect(byId.get("e")).toMatchObject({ cleaned: "普通の強調がある文。", group: "md-inline" });
  });

  it("leaves plain and annotated lines alone", () => {
    expect(byId.has("f")).toBe(false);
    expect(byId.has("g")).toBe(false);
  });
});

describe("heading candidates", () => {
  const lines = [
    line("a", "第一章　出会い"),
    line("b", "春だった。"),
    line("c", "薫子"),
    line("d", "同じ段落の短い行", { alone: false }),
    line("e", "あ".repeat(31)),
    line("f", "「台詞」"),
    line("g", "tt"),
  ];

  it("keeps short stand-alone lines that do not end like a sentence", () => {
    const ids = headingCandidates(lines, new Set(["g"])).map((l) => l.id);
    expect(ids).toEqual(["a", "c"]);
  });

  it("sends each candidate with its neighbouring lines", () => {
    const request = structureRequest(lines, [lines[0], lines[2]], {
      requestId: "r",
      sourceLang: "ja",
      title: "本",
    });
    expect(request.lines).toEqual([
      { text: "第一章　出会い", before: null, after: "春だった。" },
      { text: "薫子", before: "春だった。", after: "同じ段落の短い行" },
    ]);
  });

  it("turns the model's labels into proposals, ignoring body and garbage", () => {
    const candidates = [lines[0], lines[2], lines[6], lines[1]];
    const proposals = labelledProposals(candidates, "[1] heading\n[2] body\n[3] Noise\n[4] 标题");
    expect(proposals.map((p) => [p.lineId, p.group, p.suggestion])).toEqual([
      ["a", "ai-heading", "heading"],
      ["g", "ai-noise", "delete"],
    ]);
  });
});

describe("choicesToActions", () => {
  const proposals = detectMarkdown([
    line("a", "## 第一章"),
    line("b", "<!-- x -->"),
    line("c", "> 引用"),
    line("d", "# 第二章"),
  ]);
  const choose = (entries: [string, LineChoice][]) =>
    Object.fromEntries(choicesToActions(proposals, new Map(entries)));

  it("maps each choice to a line edit", () => {
    expect(
      choose([
        ["a", "heading"],
        ["b", "delete"],
        ["c", "body"],
        ["d", "skip"],
      ]),
    ).toEqual({
      a: { kind: "heading", level: 2, text: "第一章" },
      b: { kind: "delete" },
      c: { kind: "text", text: "引用" },
    });
  });

  it("cannot keep a line that has nothing left after cleaning", () => {
    expect(choose([["b", "heading"]])).toEqual({});
  });

  it("keeping an AI-suggested line as body changes nothing", () => {
    const ai = labelledProposals([line("x", "薫子")], "[1] heading");
    expect(choicesToActions(ai, new Map([["x", "body"]])).size).toBe(0);
    expect(choicesToActions(ai, new Map([["x", "heading"]])).get("x")).toEqual({
      kind: "heading",
      level: null,
    });
  });
});
