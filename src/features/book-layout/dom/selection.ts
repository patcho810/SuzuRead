import type { TextRange } from "../../../types/layout";

/** Read only source spans: ruby, translation and footnote text are decorations. */
export function selectedSourceRanges(host: HTMLElement, selection: Selection | null): TextRange[] {
  if (!selection?.rangeCount || selection.isCollapsed) return [];
  const selected = selection.getRangeAt(0);
  const ranges: TextRange[] = [];
  for (const node of host.querySelectorAll<HTMLElement>("[data-source-start]")) {
    const text = node.firstChild;
    if (!(text instanceof Text) || !selected.intersectsNode(text)) continue;
    const start =
      Number(node.dataset.sourceStart) +
      (selected.startContainer === text ? selected.startOffset : 0);
    const end =
      Number(node.dataset.sourceStart) +
      (selected.endContainer === text ? selected.endOffset : text.length);
    if (end <= start) continue;
    const previous = ranges[ranges.length - 1];
    if (previous?.sentence_id === node.dataset.sentenceId && previous.end === start)
      previous.end = end;
    else ranges.push({ sentence_id: node.dataset.sentenceId!, start, end });
  }
  return ranges;
}
