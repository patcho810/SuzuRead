import type { Block, Sentence } from "../../../types/srpkg";
import type { MeasuredNote, MeasuredUnit, PageGeometry } from "../model/types";
import { numberedNotes, type NumberedNote } from "../model/annotations";
import { sourceLines } from "../model/sourceLines";
import { sentenceText } from "../model/sentenceText";
import { blankSourceLines } from "../model/spacing";
import { renderContent, referencedNotes, type RenderContext, type UnitContent } from "./content";
import { measuredSourceRows, measuredTextRows } from "./measureLines";
import { wholeSentence } from "./sourceText";

export interface MeasuredContent {
  content: UnitContent;
  /** Width before fitting an authored composition into the reader's column. */
  width: number;
  baseScale: number;
}

export interface MeasuredDocument {
  units: MeasuredUnit[];
  content: Map<string, MeasuredContent>;
  notes: NumberedNote[];
  measuredNotes: MeasuredNote[];
}

interface MeasurementOptions {
  blocks: Block[];
  bilingual: boolean;
  width: number;
  paragraphGap: number;
  geometry: PageGeometry;
  /** Mounted, hidden DOM container inheriting the same typography as visible pages. */
  host: HTMLElement;
  assetUrl: (path: string) => string;
  signal?: AbortSignal;
}

/** Layout work can be cancelled when the user changes chapter, font, or window size. */
export async function measureDocument(options: MeasurementOptions): Promise<MeasuredDocument> {
  const { blocks, host, width, geometry, bilingual, signal } = options;
  const result: MeasuredDocument = {
    units: [],
    content: new Map(),
    notes: numberedNotes(blocks),
    measuredNotes: [],
  };
  const context: RenderContext = {
    notes: result.notes,
    gridStep: geometry.gridStep,
    assetUrl: options.assetUrl,
  };
  const translationOffsets = new Map<string, number>();
  if (width <= 0) throw new Error("正文区域太窄，无法分页。");
  host.style.width = `${width}px`;
  await document.fonts.ready;
  signal?.throwIfAborted();

  function measure(content: UnitContent): { element: HTMLElement; height: number } {
    signal?.throwIfAborted();
    const element = renderContent(content, context);
    host.replaceChildren(element);
    return { element, height: element.getBoundingClientRect().height };
  }

  function add(
    content: UnitContent,
    height: number,
    paragraphId: string,
    noteIds: string[],
    gapBefore = 0,
    baseScale = 1,
    renderWidth = width,
  ) {
    const id = `unit-${result.units.length}`;
    const scalable = content.kind === "composition" || content.kind === "image";
    result.units.push({
      id,
      blockId: content.block.id,
      paragraphId,
      height: Math.max(1, height),
      gapBefore,
      noteIds,
      scalable,
      keepWithNext: content.kind !== "space" && content.block.type === "heading",
    });
    result.content.set(id, { content, width: renderWidth, baseScale });
  }

  function addBlankLines(block: Block, count: number) {
    for (let index = 0; index < count; index++) {
      add(
        { kind: "space", block },
        geometry.gridStep,
        `${block.id}:space:${result.units.length}`,
        [],
      );
    }
  }

  function addFlowLine(
    block: Block,
    sentences: Sentence[],
    groupId: string,
    gap: number,
    withTranslation = bilingual,
  ) {
    const source: UnitContent = {
      kind: "source",
      block,
      slices: sentences.map(wholeSentence),
      indent: sentences[0].indent,
    };
    const measured = measure(source);
    const rows = measuredSourceRows(measured.element, source.slices);
    for (let index = 0; index < rows.length; index++) {
      const line: UnitContent = {
        ...source,
        slices: rows[index],
        indent: index === 0 && source.indent,
      };
      const { height } = measure(line);
      add(line, height, groupId, referencedNotes(rows[index], result.notes), index === 0 ? gap : 0);
    }
    if (!rows.length) add(source, geometry.gridStep, groupId, [], gap);
    const translation = withTranslation
      ? sentences.map((sentence) => sentence.translation?.text ?? "").join("")
      : "";
    const firstTranslated = sentences.find((sentence) => sentence.translation?.text);
    const offset = translationOffsets.get(firstTranslated?.id ?? "") ?? 0;
    addTranslation(block, translation, groupId, firstTranslated?.id ?? null, offset);
  }

  function addTranslation(
    block: Block,
    translation: string,
    groupId: string,
    sentenceId: string | null,
    offset = 0,
  ) {
    if (!translation) return;
    const target: UnitContent = {
      kind: "translation",
      block,
      text: translation,
      sentenceId,
    };
    const targetRows = measuredTextRows(measure(target).element);
    for (let index = 0; index < targetRows.length; index++) {
      const row = targetRows[index];
      const line: UnitContent = {
        ...target,
        text: translation.slice(row.start, row.end),
        offset: offset + row.start,
      };
      add(line, measure(line).height, groupId, [], index === 0 ? geometry.gridStep * 0.25 : 0);
    }
  }

  // Measure footnotes at the same width used after reserving their visible number column.
  for (const note of result.notes) {
    if (!note.text.length) continue;
    const paragraph = document.createElement("p");
    paragraph.className = "book-footnote-text";
    paragraph.style.width = `${Math.max(1, width - 30)}px`;
    paragraph.textContent = note.text;
    host.replaceChildren(paragraph);
    result.measuredNotes.push({ id: note.id, lines: measuredTextRows(paragraph) });
  }
  // Empty legacy notes have no body to paginate and should not produce a dangling marker.
  result.notes = result.notes.filter((note) => note.text.length > 0);
  context.notes = result.notes;

  for (let blockIndex = 0; blockIndex < blocks.length; blockIndex++) {
    const block = blocks[blockIndex];
    const firstUnit = result.units.length;
    const gap = block.source_spacing ? 0 : options.paragraphGap;
    const blankLines = block.source_spacing
      ? blankSourceLines(block.source_spacing.before, blockIndex === 0)
      : block.gap_before;
    addBlankLines(block, blankLines);
    if (block.type === "image" || block.layout?.mode === "composed") {
      const content: UnitContent = {
        kind: block.type === "image" ? "image" : "composition",
        block,
        bilingual,
      };
      const { element } = measure(content);
      const images = [...element.querySelectorAll("img")];
      for (const image of images) {
        try {
          await image.decode();
        } catch {
          image.alt = `${image.alt}（图片未能载入）`;
        }
        signal?.throwIfAborted();
      }
      const composedWidths =
        content.kind === "composition"
          ? [...element.querySelectorAll<HTMLElement>(".book-composition__source > p")].map(
              (line) => {
                const range = document.createRange();
                range.selectNodeContents(line);
                const style = getComputedStyle(line);
                return (
                  range.getBoundingClientRect().width + Number.parseFloat(style.paddingInlineStart)
                );
              },
            )
          : [];
      const renderWidth = Math.max(width, element.scrollWidth, ...composedWidths);
      const baseScale = width / renderWidth;
      if (baseScale < 1) {
        element.style.width = `${renderWidth}px`;
      }
      if (content.kind === "composition") {
        const source = element.querySelector<HTMLElement>(".book-composition__source")!;
        // Absolute rows do not size their parent. Include the actual last line box,
        // especially when authored readings or heading fonts make it taller.
        content.sourceHeight = Math.max(
          source.offsetHeight,
          ...[...source.children].map((child) => {
            const line = child as HTMLElement;
            return line.offsetTop + line.getBoundingClientRect().height;
          }),
        );
        source.style.minHeight = `${content.sourceHeight}px`;
      }
      const height = element.getBoundingClientRect().height;
      add(
        content,
        height * baseScale,
        block.id,
        result.notes.filter((note) => note.blockId === block.id).map((note) => note.id),
        gap,
        baseScale,
        renderWidth,
      );
    } else {
      const lines = sourceLines(block.sentences);
      const translated = sentenceText(block.sentences, "translation");
      for (const range of translated.ranges) translationOffsets.set(range.sentenceId, range.start);
      const paragraphTranslation = bilingual ? translated.text : "";
      const paragraphHeight = lines.reduce(
        (height, sentences) =>
          height +
          measure({
            kind: "source",
            block,
            slices: sentences.map(wholeSentence),
            indent: sentences[0].indent,
          }).height,
        0,
      );
      const pairedHeight = paragraphTranslation
        ? measure({ kind: "translation", block, text: paragraphTranslation, sentenceId: null })
            .height
        : 0;
      const pairWholeParagraph =
        !!paragraphTranslation &&
        paragraphHeight + pairedHeight + geometry.gridStep * 0.25 <=
          geometry.height * (1 - geometry.footnoteFraction);
      for (let index = 0; index < lines.length; index++) {
        const sentences = lines[index];
        if (pairWholeParagraph) {
          addFlowLine(block, sentences, block.id, index === 0 ? gap : 0, false);
          continue;
        }
        const source: UnitContent = {
          kind: "source",
          block,
          slices: sentences.map(wholeSentence),
          indent: sentences[0].indent,
        };
        const sourceHeight = measure(source).height;
        const text = bilingual
          ? sentences.map((sentence) => sentence.translation?.text ?? "").join("")
          : "";
        const translationHeight = text
          ? measure({ kind: "translation", block, text, sentenceId: null }).height
          : 0;
        // Very long bilingual paragraphs are paired by sentence to avoid pages of
        // source text followed much later by all translations. Short ones stay intact.
        const splitPairs =
          bilingual &&
          sentences.length > 1 &&
          sourceHeight + translationHeight > geometry.height * (1 - geometry.footnoteFraction);
        const groups = splitPairs ? sentences.map((sentence) => [sentence]) : [sentences];
        for (let group = 0; group < groups.length; group++) {
          const first = index === 0 && group === 0;
          addFlowLine(block, groups[group], `${block.id}:${index}:${group}`, first ? gap : 0);
        }
      }
      if (pairWholeParagraph) addTranslation(block, paragraphTranslation, block.id, null);
    }
    if (block.source_spacing) addBlankLines(block, blankSourceLines(block.source_spacing.after));
    const added = result.units.slice(firstUnit);
    if (added.length) {
      added[0].breakBefore = block.layout?.page_break_before;
      added[added.length - 1].breakAfter = block.layout?.page_break_after;
      if (added[0].breakBefore && added[added.length - 1].breakAfter) {
        added[0].verticalPosition = block.layout?.vertical_position;
      }
      // Only the final heading row needs to keep the next paragraph with it.
      for (const unit of added.slice(0, -1)) unit.keepWithNext = false;
    }
    if (blockIndex % 8 === 7)
      await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    signal?.throwIfAborted();
  }
  host.replaceChildren();
  return result;
}
