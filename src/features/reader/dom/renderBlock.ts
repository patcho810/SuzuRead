import type { Block, Sentence } from "../../../types/srpkg";
import type { NumberedNote } from "../../book-layout/model/annotations";
import { sourceLines } from "../../book-layout/model/sourceLines";
import { blankSourceLines } from "../../book-layout/model/spacing";
import { sourceNode, wholeSentence } from "../../book-layout/dom/sourceText";

export interface BlockRenderOptions {
  bilingual: boolean;
  /** Sentence-by-sentence pairs instead of a paragraph followed by its translation. */
  interlinear: boolean;
  notes: NumberedNote[];
  assetUrl: (path: string) => string;
  firstInChapter: boolean;
  /** The previous block asked for a page break after itself. */
  previousBreakAfter?: boolean;
}

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** Author layout as clamped CSS variables and fixed classes, never as style strings. */
function applyLayout(root: HTMLElement, layout: Block["layout"]): void {
  if (!layout) return;
  const em = (name: string, value: number | null | undefined, min: number, max: number) => {
    if (value != null && Number.isFinite(value))
      root.style.setProperty(name, `${clamp(value, min, max)}em`);
  };
  em("--block-start-indent", layout.start_indent, 0, 20);
  em("--block-end-indent", layout.end_indent, 0, 20);
  em("--block-text-indent", layout.text_indent, -20, 20);
  if (layout.text_indent != null) root.classList.add("flow-block--text-indent");
  if (layout.scale != null && Number.isFinite(layout.scale)) {
    root.classList.add("flow-block--scaled");
    root.style.setProperty("--block-scale", String(clamp(layout.scale, 0.5, 3)));
  }
  if (layout.font) root.classList.add(`flow-block--font-${layout.font}`);
  if (layout.no_wrap) root.classList.add("flow-block--no-wrap");
}

function paragraph(className: string, text?: string): HTMLParagraphElement {
  const element = document.createElement("p");
  element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

/**
 * One block as flowing DOM. Book text only ever reaches the page through
 * textContent (via sourceNode), never innerHTML.
 */
export function renderBlock(block: Block, options: BlockRenderOptions): HTMLElement {
  const root = document.createElement("div");
  root.className = "flow-block";
  root.dataset.blockId = block.id;

  // Blank source lines become real empty lines; otherwise use the reader's paragraph gap.
  const blankBefore = block.source_spacing
    ? blankSourceLines(block.source_spacing.before, options.firstInChapter)
    : block.gap_before;
  const blankAfter = block.source_spacing ? blankSourceLines(block.source_spacing.after) : 0;
  if (blankBefore) {
    const pad = `calc(${blankBefore} * var(--flow-line))`;
    root.style.paddingTop = pad;
    root.style.setProperty("--flow-pad-top", pad);
  }
  if (blankAfter) {
    const pad = `calc(${blankAfter} * var(--flow-line))`;
    root.style.paddingBottom = pad;
    root.style.setProperty("--flow-pad-bottom", pad);
  }
  if (block.source_spacing) root.classList.add("flow-block--literal");

  const layout = block.layout;
  if (layout?.page_break_before && layout.page_break_after) {
    // A block alone on its page sits in the vertical middle.
    root.classList.add("flow-block--page");
  } else if (layout?.page_break_before || options.previousBreakAfter)
    root.classList.add("flow-block--break");
  if (layout?.align && layout.align !== "start") root.style.textAlign = layout.align;
  applyLayout(root, layout);

  if (block.type === "separator") {
    root.classList.add("flow-block--separator");
    const rule = document.createElement("hr");
    rule.className = "book-separator";
    root.append(rule);
    return root;
  }

  if (block.type === "image") {
    const figure = document.createElement("figure");
    figure.className = "book-image";
    const payload = block.image;
    if (payload) {
      const image = document.createElement("img");
      image.src = options.assetUrl(payload.src);
      image.alt = payload.alt ?? "插图";
      image.loading = "lazy";
      if (payload.width) image.width = payload.width;
      if (payload.height) image.height = payload.height;
      figure.append(image);
      if (payload.caption) figure.append(paragraph("book-translation", payload.caption));
    }
    if (options.bilingual && block.translation)
      figure.append(paragraph("book-translation", block.translation.text));
    root.append(figure);
    return root;
  }

  const heading = block.type === "heading";
  if (heading) {
    root.classList.add("flow-block--heading");
    root.setAttribute("role", "heading");
    root.setAttribute("aria-level", String(layout?.heading_level ?? 2));
  }
  // `indent` marks the sentence that opens an indented source line; its translation
  // is indented the same way so the pair lines up.
  const indented = (sentence: Sentence) => sentence.indent && !heading;
  const translation = (text: string, indent: boolean, extra = "") =>
    paragraph(`book-translation${extra}${indent ? " book-translation--indent" : ""}`, text);

  // The translation of the paragraph's first line takes its first-line indent too.
  const first = (index: number) => (index === 0 ? " book-translation--first" : "");
  if (options.bilingual && options.interlinear) {
    block.sentences.forEach((sentence, index) => {
      const element = paragraph("book-source");
      if (indented(sentence)) element.classList.add("book-source--indent");
      element.append(sourceNode(wholeSentence(sentence), options.notes, options));
      root.append(element);
      if (sentence.translation?.text)
        root.append(
          translation(
            sentence.translation.text,
            indented(sentence),
            ` book-translation--line${first(index)}`,
          ),
        );
    });
    root.classList.add("flow-block--interlinear");
    return root;
  }
  const lines = sourceLines(block.sentences);
  for (const line of lines) {
    const element = paragraph("book-source");
    if (indented(line[0])) element.classList.add("book-source--indent");
    for (const sentence of line)
      element.append(sourceNode(wholeSentence(sentence), options.notes, options));
    root.append(element);
  }
  if (options.bilingual) {
    // One translation line per source line, after the whole source paragraph.
    lines.forEach((line, index) => {
      const text = line.map((sentence) => sentence.translation?.text ?? "").join("");
      if (text) root.append(translation(text, indented(line[0]), first(index)));
    });
  }
  return root;
}
