// AI 回答的安全 Markdown 子集解析。
// 只产出结构化节点，交给 RichBlocks / RichInline 用模板渲染，全程不经 v-html；
// 表格、链接、图片、HTML 不做特殊处理，按普通文本保留（插值渲染时尖括号天然无害）。
// 回答是流式到达的：未闭合的代码块延伸到末尾，未闭合的行内标记按字面显示。

export type InlineNode =
  | { type: "text"; text: string }
  | { type: "strong"; children: InlineNode[] }
  | { type: "em"; children: InlineNode[] }
  | { type: "code"; text: string }
  /** 阅读页回答里指向本章某段的 `[Pn]`，只有引用映射里有的标签才会变成它。 */
  | { type: "cite"; label: string; blockId: string }
  | { type: "br" };

export type ListItem = { children: InlineNode[]; lists: ListNode[] };

export type ListNode = { type: "list"; ordered: boolean; start: number; items: ListItem[] };

export type BlockNode =
  | { type: "paragraph"; children: InlineNode[] }
  | { type: "heading"; level: 1 | 2 | 3; children: InlineNode[] }
  | ListNode
  | { type: "quote"; children: InlineNode[] }
  | { type: "code"; text: string }
  | { type: "rule" };

type Fence = { char: string; length: number; indent: number };
type ItemLine = { indent: number; ordered: boolean; start: number; content: string };
type OpenList = { indent: number; list: ListNode };

const HEADING = /^(#{1,6})[ \t]+(.*)$/;
const BULLET_ITEM = /^[-*+][ \t]+(.*)$/;
const ORDERED_ITEM = /^(\d{1,9})[.)][ \t]+(.*)$/;
const FENCE = /^(`{3,}|~{3,})(.*)$/;

export function parseRichText(src: string): BlockNode[] {
  const lines = src.replace(/\r\n?/g, "\n").split("\n");
  const blocks: BlockNode[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (isBlank(line)) {
      index += 1;
      continue;
    }
    const fence = matchFence(line);
    if (fence) {
      index = parseFence(lines, index, fence, blocks);
      continue;
    }
    if (isRule(line)) {
      blocks.push({ type: "rule" });
      index += 1;
      continue;
    }
    const heading = matchHeading(line);
    if (heading) {
      blocks.push(heading);
      index += 1;
      continue;
    }
    if (matchListItem(line)) {
      index = parseList(lines, index, blocks);
      continue;
    }
    if (quoteContent(line) !== null) {
      index = parseQuote(lines, index, blocks);
      continue;
    }
    index = parseParagraph(lines, index, blocks);
  }
  return blocks;
}

// ---------- 块级 ----------

function parseParagraph(lines: string[], start: number, blocks: BlockNode[]): number {
  const children: InlineNode[] = [];
  let index = start;
  while (index < lines.length && !isBlank(lines[index])) {
    if (index > start && interruptsParagraph(lines[index])) break;
    // 回答里的单换行有意义（中文尤甚），保留为软换行。
    if (children.length > 0) children.push({ type: "br" });
    children.push(...parseInline(trimAscii(lines[index])));
    index += 1;
  }
  blocks.push({ type: "paragraph", children });
  return index;
}

function interruptsParagraph(line: string): boolean {
  return (
    matchFence(line) !== null ||
    isRule(line) ||
    HEADING.test(trimAscii(line)) ||
    matchListItem(line) !== null ||
    quoteContent(line) !== null
  );
}

function matchHeading(line: string): BlockNode | null {
  const match = HEADING.exec(trimAscii(line));
  if (!match) return null;
  // 去掉可选的收尾 #（"## 标题 ##"）。
  const content = match[2].replace(/[ \t]+#+$/, "");
  const level = Math.min(match[1].length, 3) as 1 | 2 | 3;
  return { type: "heading", level, children: parseInline(trimAscii(content)) };
}

function matchFence(line: string): Fence | null {
  const { width, rest } = splitIndent(line);
  const match = FENCE.exec(rest);
  if (!match) return null;
  const marker = match[1];
  // 反引号 fence 的 info string 不能再含反引号，否则那是一段行内代码。
  if (marker[0] === "`" && match[2].includes("`")) return null;
  return { char: marker[0], length: marker.length, indent: width };
}

function parseFence(lines: string[], start: number, fence: Fence, blocks: BlockNode[]): number {
  const body: string[] = [];
  let index = start + 1;
  while (index < lines.length && !isClosingFence(lines[index], fence)) {
    body.push(stripIndent(lines[index], fence.indent));
    index += 1;
  }
  // 流式输出时 fence 可能尚未闭合；末尾空行没有信息量，去掉。
  while (body.length > 0 && isBlank(body[body.length - 1])) body.pop();
  blocks.push({ type: "code", text: body.join("\n") });
  return index < lines.length ? index + 1 : index;
}

function isClosingFence(line: string, fence: Fence): boolean {
  const rest = trimAscii(line);
  return rest.length >= fence.length && isRunOf(rest, fence.char);
}

function isRule(line: string): boolean {
  const compact = line.replace(/[ \t]/g, "");
  const first = compact[0];
  return (
    compact.length >= 3 &&
    (first === "-" || first === "*" || first === "_") &&
    isRunOf(compact, first)
  );
}

function matchListItem(line: string): ItemLine | null {
  const { width, rest } = splitIndent(line);
  const bullet = BULLET_ITEM.exec(rest);
  if (bullet) return { indent: width, ordered: false, start: 1, content: bullet[1] };
  const ordered = ORDERED_ITEM.exec(rest);
  if (ordered) {
    return { indent: width, ordered: true, start: Number(ordered[1]), content: ordered[2] };
  }
  return null;
}

// 列表按缩进分层：用栈记录各层列表及其标记缩进。
// 缩进的非列表行续接最深一层的最后一项；不缩进的非列表行结束列表
// （不做 CommonMark 的惰性续行，顶格行在回答里多半是新段落）。
function parseList(lines: string[], start: number, blocks: BlockNode[]): number {
  const stack: OpenList[] = [];
  let index = start;
  while (index < lines.length) {
    const line = lines[index];
    if (isBlank(line)) {
      // 列表项之间的空行不拆开列表（松散列表），由下一个非空行决定是否结束。
      index += 1;
      continue;
    }
    if (isRule(line)) break;
    const item = matchListItem(line);
    if (item) {
      placeItem(stack, item, blocks);
      index += 1;
      continue;
    }
    const { width, rest } = splitIndent(line);
    // 缩进的代码块跳出列表，交给外层按代码块解析。
    if (width === 0 || matchFence(rest)) break;
    appendContinuation(stack, rest);
    index += 1;
  }
  return index;
}

function placeItem(stack: OpenList[], line: ItemLine, blocks: BlockNode[]) {
  let closed: OpenList | undefined;
  while (stack.length > 0 && stack[stack.length - 1].indent > line.indent) closed = stack.pop();
  const entry: ListItem = { children: parseInline(trimAscii(line.content)), lists: [] };
  const top = stack[stack.length - 1];

  if (top && top.indent === line.indent && top.list.ordered === line.ordered) {
    top.list.items.push(entry);
    return;
  }
  if (closed && (!top || top.indent < line.indent) && closed.list.ordered === line.ordered) {
    // 缩进落在两层之间（前面的项缩进更深）：并回刚退出的那一层，并以本行缩进为准。
    closed.indent = line.indent;
    closed.list.items.push(entry);
    stack.push(closed);
    return;
  }

  const list: ListNode = { type: "list", ordered: line.ordered, start: line.start, items: [entry] };
  if (top && top.indent === line.indent) {
    // 同一层换了列表类型：结束旧列表，在同一位置另起兄弟列表。
    stack.pop();
    const parent = stack[stack.length - 1];
    if (parent) lastItem(parent.list).lists.push(list);
    else blocks.push(list);
  } else if (top) {
    // 缩进更深：挂到上一项下面作为子列表。
    lastItem(top.list).lists.push(list);
  } else {
    blocks.push(list);
  }
  stack.push({ indent: line.indent, list });
}

function appendContinuation(stack: OpenList[], text: string) {
  const item = lastItem(stack[stack.length - 1].list);
  if (item.children.length > 0) item.children.push({ type: "br" });
  item.children.push(...parseInline(trimAscii(text)));
}

function lastItem(list: ListNode): ListItem {
  return list.items[list.items.length - 1];
}

function quoteContent(line: string): string | null {
  const rest = line.replace(/^[ \t]+/, "");
  return rest.startsWith(">") ? rest.slice(1) : null;
}

function parseQuote(lines: string[], start: number, blocks: BlockNode[]): number {
  const children: InlineNode[] = [];
  let index = start;
  while (index < lines.length) {
    const content = quoteContent(lines[index]);
    if (content === null) break;
    // 空的 ">" 行也记一次换行，引用内的分段因此保留为一行空白。
    if (index > start) children.push({ type: "br" });
    children.push(...parseInline(trimAscii(content)));
    index += 1;
  }
  while (children.length > 0 && children[0].type === "br") children.shift();
  while (children.length > 0 && children[children.length - 1].type === "br") children.pop();
  blocks.push({ type: "quote", children });
  return index;
}

// ---------- 行内 ----------

export function parseInline(src: string): InlineNode[] {
  const nodes: InlineNode[] = [];
  let pending = "";
  const flush = () => {
    if (pending) pushText(nodes, pending);
    pending = "";
  };

  let index = 0;
  while (index < src.length) {
    const ch = src[index];

    if (ch === "`") {
      const run = runLength(src, index, "`");
      const close = findBacktickRun(src, index + run, run);
      if (close >= 0) {
        flush();
        nodes.push({ type: "code", text: normalizeCodeSpan(src.slice(index + run, close)) });
        index = close + run;
      } else {
        pending += src.slice(index, index + run);
        index += run;
      }
      continue;
    }

    if ((ch === "*" || ch === "_") && src[index + 1] === ch) {
      const marker = ch === "*" ? "**" : "__";
      const close = canOpenStrong(src, index) ? findStrongCloser(src, index + 2, marker) : -1;
      if (close > index + 2) {
        flush();
        nodes.push({ type: "strong", children: parseInline(src.slice(index + 2, close)) });
        index = close + 2;
      } else {
        // 未闭合（或无法开启）的双标记按字面保留，两个字符一起跳过。
        pending += marker;
        index += 2;
      }
      continue;
    }

    if (ch === "*" && !isSpace(src[index + 1])) {
      const close = findEmCloser(src, index + 1);
      if (close > index + 1) {
        flush();
        nodes.push({ type: "em", children: parseInline(src.slice(index + 1, close)) });
        index = close + 1;
        continue;
      }
    }

    pending += ch;
    index += 1;
  }
  flush();
  return nodes;
}

function canOpenStrong(src: string, index: number): boolean {
  if (isSpace(src[index + 2])) return false;
  // "__" 不能开在单词内部（my__var），"**" 没有这个限制。
  return src[index] === "*" || !isWordChar(src[index - 1]);
}

function findStrongCloser(src: string, from: number, marker: "**" | "__"): number {
  const ch = marker[0];
  let index = from;
  while (index < src.length) {
    if (src[index] === "`") {
      index = skipCodeSpan(src, index);
      continue;
    }
    if (src[index] === ch && src[index + 1] === ch) {
      const run = runLength(src, index, ch);
      // "***粗斜体***"：内容以星号开头时取后两个星号收尾，让内层斜体先闭合。
      const close = run === 3 && src[from] === ch ? index + 1 : index;
      if (!isSpace(src[index - 1]) && (ch === "*" || !isWordChar(src[close + 2]))) return close;
      index += run;
      continue;
    }
    index += 1;
  }
  return -1;
}

function findEmCloser(src: string, from: number): number {
  let index = from;
  while (index < src.length) {
    const ch = src[index];
    if (ch === "`") {
      index = skipCodeSpan(src, index);
      continue;
    }
    if (ch === "*") {
      // 成对的 ** 属于内层粗体，整串跳过；奇数长度的星号串（如 "***"）由最后一颗收尾斜体。
      const run = runLength(src, index, "*");
      if (run % 2 === 1 && !isSpace(src[index - 1])) return index + run - 1;
      index += run;
      continue;
    }
    index += 1;
  }
  return -1;
}

function skipCodeSpan(src: string, index: number): number {
  const run = runLength(src, index, "`");
  const close = findBacktickRun(src, index + run, run);
  return close >= 0 ? close + run : index + run;
}

/** 找长度恰好为 run 的反引号串（CommonMark 的行内代码闭合规则）。 */
function findBacktickRun(src: string, from: number, run: number): number {
  let index = from;
  while (index < src.length) {
    if (src[index] !== "`") {
      index += 1;
      continue;
    }
    const length = runLength(src, index, "`");
    if (length === run) return index;
    index += length;
  }
  return -1;
}

function normalizeCodeSpan(code: string): string {
  // 与 CommonMark 一致：首尾各有一个空格且内容不全是空格时，各去掉一个。
  const padded = code.length >= 2 && code[0] === " " && code[code.length - 1] === " ";
  return padded && code.trim() ? code.slice(1, -1) : code;
}

function pushText(nodes: InlineNode[], text: string) {
  const last = nodes[nodes.length - 1];
  if (last && last.type === "text") last.text += text;
  else nodes.push({ type: "text", text });
}

// ---------- 通用 ----------

function splitIndent(line: string): { width: number; rest: string } {
  let width = 0;
  let index = 0;
  while (index < line.length && (line[index] === " " || line[index] === "\t")) {
    width += line[index] === "\t" ? 4 : 1;
    index += 1;
  }
  return { width, rest: line.slice(index) };
}

function stripIndent(line: string, width: number): string {
  let index = 0;
  while (index < width && line[index] === " ") index += 1;
  return line.slice(index);
}

/** 只去 ASCII 空白，保留全角空格等 CJK 排版字符。 */
function trimAscii(text: string): string {
  return text.replace(/^[ \t]+|[ \t]+$/g, "");
}

function isBlank(line: string): boolean {
  return /^[ \t]*$/.test(line);
}

function isRunOf(text: string, ch: string): boolean {
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] !== ch) return false;
  }
  return text.length > 0;
}

function runLength(src: string, index: number, ch: string): number {
  let end = index;
  while (src[end] === ch) end += 1;
  return end - index;
}

function isSpace(ch: string | undefined): boolean {
  return ch === undefined || /\s/.test(ch);
}

function isWordChar(ch: string | undefined): boolean {
  return ch !== undefined && /[A-Za-z0-9]/.test(ch);
}

// ---------- 段落引用 ----------

const CITATION = /\[P(\d{1,5})\]/g;

/** 把文本里映射中存在的 `[Pn]` 换成引用节点；代码里的、映射里没有的保持原样。 */
export function linkCitations(blocks: BlockNode[], refs: Record<string, string>): BlockNode[] {
  if (!Object.keys(refs).length) return blocks;
  const inline = (nodes: InlineNode[]): InlineNode[] =>
    nodes.flatMap((node): InlineNode[] => {
      if (node.type === "strong" || node.type === "em")
        return [{ ...node, children: inline(node.children) }];
      return node.type === "text" ? splitCitations(node.text, refs) : [node];
    });
  const list = (node: ListNode): ListNode => ({
    ...node,
    items: node.items.map((item) => ({
      children: inline(item.children),
      lists: item.lists.map(list),
    })),
  });
  return blocks.map((block) => {
    if (block.type === "list") return list(block);
    if ("children" in block) return { ...block, children: inline(block.children) };
    return block;
  });
}

function splitCitations(text: string, refs: Record<string, string>): InlineNode[] {
  const nodes: InlineNode[] = [];
  let last = 0;
  for (const match of text.matchAll(CITATION)) {
    const blockId = refs[String(Number(match[1]))];
    if (!blockId) continue;
    if (match.index > last) nodes.push({ type: "text", text: text.slice(last, match.index) });
    nodes.push({ type: "cite", label: match[0], blockId });
    last = match.index + match[0].length;
  }
  if (last === 0) return [{ type: "text", text }];
  if (last < text.length) nodes.push({ type: "text", text: text.slice(last) });
  return nodes;
}
