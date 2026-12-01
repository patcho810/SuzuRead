import type { TextRange } from "../../../types/layout";

/**
 * Read only source spans: ruby, translation and footnote text are decorations.
 * Text leaves (`data-source-start`) map the selection's offsets inside their text node;
 * an inline image unit (`data-image-start`) is indivisible and counts whole when touched.
 */
export function selectedSourceRanges(host: HTMLElement, selection: Selection | null): TextRange[] {
  if (!selection?.rangeCount || selection.isCollapsed) return [];
  const selected = selection.getRangeAt(0);
  const ranges: TextRange[] = [];
  for (const node of host.querySelectorAll<HTMLElement>(
    "[data-source-start], [data-image-start]",
  )) {
    let start: number;
    let end: number;
    if (node.dataset.imageStart !== undefined) {
      if (!selected.intersectsNode(node)) continue;
      start = Number(node.dataset.imageStart);
      end = Number(node.dataset.imageEnd);
    } else {
      const text = node.firstChild;
      if (!(text instanceof Text) || !selected.intersectsNode(text)) continue;
      start =
        Number(node.dataset.sourceStart) +
        (selected.startContainer === text ? selected.startOffset : 0);
      end =
        Number(node.dataset.sourceStart) +
        (selected.endContainer === text ? selected.endOffset : text.length);
    }
    if (end <= start) continue;
    const previous = ranges[ranges.length - 1];
    if (previous?.sentence_id === node.dataset.sentenceId && previous.end === start)
      previous.end = end;
    else ranges.push({ sentence_id: node.dataset.sentenceId!, start, end });
  }
  return ranges;
}

/** The leaf or image unit under a DOM point, with its source start offset. */
export function sourceLeaf(node: Node | null): HTMLElement | null {
  return (
    (node instanceof HTMLElement ? node : node?.parentElement)?.closest<HTMLElement>(
      "[data-source-start], [data-image-start]",
    ) ?? null
  );
}

export function leafStart(leaf: HTMLElement): number {
  return Number(leaf.dataset.sourceStart ?? leaf.dataset.imageStart);
}
