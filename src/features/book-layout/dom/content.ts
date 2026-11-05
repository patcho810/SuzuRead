import type { Block, Sentence } from "../../../types/srpkg";
import type { NumberedNote } from "../model/annotations";
import type { SourceSlice } from "./sourceText";
import { sourceNode, wholeSentence } from "./sourceText";
import { sourceLines } from "../model/sourceLines";

export type UnitContent =
  | { kind: "source"; block: Block; slices: SourceSlice[]; indent: boolean }
  | { kind: "translation"; block: Block; text: string; sentenceId: string | null; offset?: number }
  | { kind: "composition"; block: Block; bilingual: boolean; sourceHeight?: number }
  | { kind: "space"; block: Block }
  | { kind: "image"; block: Block; bilingual: boolean };

export interface RenderContext {
  notes: NumberedNote[];
  gridStep: number;
  assetUrl: (path: string) => string;
}

function sourceParagraph(
  block: Block,
  slices: SourceSlice[],
  indent: boolean,
  context: RenderContext,
): HTMLElement {
  const paragraph = document.createElement("p");
  paragraph.className = "book-source";
  paragraph.dataset.blockId = block.id;
  paragraph.style.textAlign = block.layout?.align ?? "start";
  if (indent) paragraph.style.textIndent = "var(--reader-indent, 2em)";
  if (block.type === "heading") {
    paragraph.classList.add("book-heading");
    paragraph.setAttribute("role", "heading");
    paragraph.setAttribute("aria-level", String(block.layout?.heading_level ?? 2));
  }
  for (const slice of slices) paragraph.append(sourceNode(slice, context.notes));
  return paragraph;
}

function translationParagraph(text: string, sentenceId: string | null): HTMLElement {
  const paragraph = document.createElement("p");
  paragraph.className = "book-translation";
  paragraph.textContent = text;
  if (sentenceId) paragraph.dataset.translationSentenceId = sentenceId;
  return paragraph;
}

function composition(
  block: Block,
  bilingual: boolean,
  context: RenderContext,
  sourceHeight?: number,
): HTMLElement {
  const root = document.createElement("div");
  root.className = "book-composition";
  const source = document.createElement("div");
  source.className = "book-composition__source";
  const positions = new Map(block.layout?.lines.map((line) => [line.sentence_id, line]) ?? []);
  let nextRow = 0;
  for (const line of sourceLines(block.sentences)) {
    const position = positions.get(line[0].id);
    const row = position?.row ?? nextRow;
    const paragraph = sourceParagraph(block, line.map(wholeSentence), line[0].indent, context);
    paragraph.style.top = `${row * context.gridStep}px`;
    paragraph.style.paddingInlineStart = `${position?.inset_em ?? 0}em`;
    source.append(paragraph);
    nextRow = row + 1;
  }
  source.style.minHeight = `${sourceHeight ?? nextRow * context.gridStep}px`;
  root.append(source);
  if (bilingual) {
    const text = block.sentences.map((sentence) => sentence.translation?.text ?? "").join("");
    if (text) root.append(translationParagraph(text, null));
  }
  return root;
}

/** Shared DOM factory: the hidden measurer and visible reader cannot drift in markup. */
export function renderContent(content: UnitContent, context: RenderContext): HTMLElement {
  let element: HTMLElement;
  if (content.kind === "source") {
    element = sourceParagraph(content.block, content.slices, content.indent, context);
  } else if (content.kind === "translation") {
    element = translationParagraph(content.text, content.sentenceId);
  } else if (content.kind === "composition") {
    element = composition(content.block, content.bilingual, context, content.sourceHeight);
  } else if (content.kind === "space") {
    element = document.createElement("div");
    element.style.height = `${context.gridStep}px`;
    element.setAttribute("aria-hidden", "true");
  } else {
    element = document.createElement("figure");
    element.className = "book-image";
    const payload = content.block.image;
    if (payload) {
      const image = document.createElement("img");
      image.src = context.assetUrl(payload.src);
      image.alt = payload.alt ?? "插图";
      if (payload.width) image.width = payload.width;
      if (payload.height) image.height = payload.height;
      element.append(image);
      if (payload.caption) element.append(translationParagraph(payload.caption, null));
    }
    if (content.bilingual && content.block.translation) {
      element.append(translationParagraph(content.block.translation.text, null));
    }
  }
  element.dataset.blockId = content.block.id;
  return element;
}

export function referencedNotes(slices: SourceSlice[], notes: NumberedNote[]): string[] {
  return notes
    .filter((note) => {
      const range = note.ranges[note.ranges.length - 1];
      return (
        range &&
        slices.some(
          (slice) =>
            slice.sentence.id === range.sentence_id &&
            range.end > slice.start &&
            range.end <= slice.end,
        )
      );
    })
    .map((note) => note.id);
}

export function sentenceTranslation(block: Block, sentence: Sentence): UnitContent {
  return {
    kind: "translation",
    block,
    text: sentence.translation?.text ?? "",
    sentenceId: sentence.id,
  };
}
