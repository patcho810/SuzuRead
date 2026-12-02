import { describe, expect, it } from "vitest";
import { linkCitations, parseInline, parseRichText } from "./richText";

const text = (value: string) => ({ type: "text", text: value });
const br = { type: "br" };

describe("parseRichText blocks", () => {
  it("keeps single line breaks inside a paragraph and splits on blank lines", () => {
    expect(parseRichText("第一行\n第二行\n\n第二段")).toEqual([
      { type: "paragraph", children: [text("第一行"), br, text("第二行")] },
      { type: "paragraph", children: [text("第二段")] },
    ]);
  });

  it("normalizes CRLF line endings", () => {
    expect(parseRichText("a\r\nb")).toEqual(parseRichText("a\nb"));
  });

  it("clamps heading levels and strips closing hashes", () => {
    expect(parseRichText("#### 小标题\n## 标题 ##")).toEqual([
      { type: "heading", level: 3, children: [text("小标题")] },
      { type: "heading", level: 2, children: [text("标题")] },
    ]);
  });

  it("keeps the start number of an ordered list", () => {
    expect(parseRichText("3. 三\n4. 四")).toEqual([
      {
        type: "list",
        ordered: true,
        start: 3,
        items: [
          { children: [text("三")], lists: [] },
          { children: [text("四")], lists: [] },
        ],
      },
    ]);
  });

  it("nests indented lists under the previous item", () => {
    expect(parseRichText("1. **词**\n   - 意思：穿过\n   - 读音：ぬける\n2. 下一项")).toEqual([
      {
        type: "list",
        ordered: true,
        start: 1,
        items: [
          {
            children: [{ type: "strong", children: [text("词")] }],
            lists: [
              {
                type: "list",
                ordered: false,
                start: 1,
                items: [
                  { children: [text("意思：穿过")], lists: [] },
                  { children: [text("读音：ぬける")], lists: [] },
                ],
              },
            ],
          },
          { children: [text("下一项")], lists: [] },
        ],
      },
    ]);
  });

  it("keeps a loose list together and ends it at an unindented line", () => {
    const blocks = parseRichText("- 一\n\n- 二\n\n段落");
    expect(blocks).toHaveLength(2);
    expect(blocks[0]).toMatchObject({ type: "list", items: [{}, {}] });
    expect(blocks[1]).toEqual({ type: "paragraph", children: [text("段落")] });
  });

  it("appends indented continuation lines to the last item", () => {
    expect(parseRichText("- 第一项\n  续行\n- 第二项")).toEqual([
      {
        type: "list",
        ordered: false,
        start: 1,
        items: [
          { children: [text("第一项"), br, text("续行")], lists: [] },
          { children: [text("第二项")], lists: [] },
        ],
      },
    ]);
  });

  it("starts a sibling list when the marker type changes", () => {
    const blocks = parseRichText("- a\n1. b");
    expect(blocks.map((block) => block.type === "list" && block.ordered)).toEqual([false, true]);
  });

  it("renders fenced code verbatim and lets an unclosed fence run to the end", () => {
    expect(parseRichText("```\n**不是粗体**\n```\n之后")).toEqual([
      { type: "code", text: "**不是粗体**" },
      { type: "paragraph", children: [text("之后")] },
    ]);
    expect(parseRichText("```js\nconst a = 1;\n")).toEqual([
      { type: "code", text: "const a = 1;" },
    ]);
  });

  it("joins consecutive quote lines", () => {
    expect(parseRichText("> 引用一\n> 引用二")).toEqual([
      { type: "quote", children: [text("引用一"), br, text("引用二")] },
    ]);
  });

  it("tells horizontal rules apart from list items", () => {
    expect(parseRichText("---\n- 项\n* * *")).toEqual([
      { type: "rule" },
      { type: "list", ordered: false, start: 1, items: [{ children: [text("项")], lists: [] }] },
      { type: "rule" },
    ]);
  });

  it("keeps HTML, links and images as plain text", () => {
    const source = "<img src=x onerror=alert(1)> [链接](http://x) ![图](y.png)";
    expect(parseRichText(source)).toEqual([{ type: "paragraph", children: [text(source)] }]);
  });

  it("shows half-streamed markers literally", () => {
    expect(parseRichText("#")).toEqual([{ type: "paragraph", children: [text("#")] }]);
  });
});

describe("parseInline", () => {
  it("parses strong, emphasis and code", () => {
    expect(parseInline("**粗** *斜* `码`")).toEqual([
      { type: "strong", children: [text("粗")] },
      text(" "),
      { type: "em", children: [text("斜")] },
      text(" "),
      { type: "code", text: "码" },
    ]);
  });

  it("leaves unclosed markers as literal text", () => {
    expect(parseInline("**粗")).toEqual([text("**粗")]);
    expect(parseInline("`未闭合")).toEqual([text("`未闭合")]);
    expect(parseInline("3 * 4 = 12")).toEqual([text("3 * 4 = 12")]);
  });

  it("protects markers inside code spans", () => {
    expect(parseInline("`**x**` 与 **y**")).toEqual([
      { type: "code", text: "**x**" },
      text(" 与 "),
      { type: "strong", children: [text("y")] },
    ]);
  });

  it("nests strong inside emphasis and handles triple stars", () => {
    expect(parseInline("*a **b** c*")).toEqual([
      {
        type: "em",
        children: [text("a "), { type: "strong", children: [text("b")] }, text(" c")],
      },
    ]);
    expect(parseInline("***粗斜体***")).toEqual([
      { type: "strong", children: [{ type: "em", children: [text("粗斜体")] }] },
    ]);
  });

  it("does not treat snake_case underscores as emphasis", () => {
    expect(parseInline("snake_case_name 与 my__var__x")).toEqual([
      text("snake_case_name 与 my__var__x"),
    ]);
    expect(parseInline("__粗体__")).toEqual([{ type: "strong", children: [text("粗体")] }]);
  });
});

describe("linkCitations", () => {
  const refs = { "2": "b2", "12": "b12" };
  const link = (src: string) => linkCitations(parseRichText(src), refs);
  const cite = (label: string, blockId: string) => ({ type: "cite", label, blockId });

  it("links only labels the answer's map knows", () => {
    expect(link("见 [P2] 和 [P3]，还有[P12]。")).toEqual([
      {
        type: "paragraph",
        children: [
          text("见 "),
          cite("[P2]", "b2"),
          text(" 和 [P3]，还有"),
          cite("[P12]", "b12"),
          text("。"),
        ],
      },
    ]);
  });

  it("links inside emphasis and nested lists but not inside code", () => {
    expect(link("- **[P2]**\n  - `[P2]`")).toEqual([
      {
        type: "list",
        ordered: false,
        start: 1,
        items: [
          {
            children: [{ type: "strong", children: [cite("[P2]", "b2")] }],
            lists: [
              {
                type: "list",
                ordered: false,
                start: 1,
                items: [{ children: [{ type: "code", text: "[P2]" }], lists: [] }],
              },
            ],
          },
        ],
      },
    ]);
  });

  it("leaves answers without a map untouched", () => {
    const blocks = parseRichText("[P2]");
    expect(linkCitations(blocks, {})).toBe(blocks);
  });
});
