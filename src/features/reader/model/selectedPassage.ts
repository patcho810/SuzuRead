import type { Block } from "../../../types/srpkg";
import type { TextRange } from "../../../types/layout";

/** Extract the original text only; authored readings and footnotes are not query text. */
export function selectedPassage(blocks: Block[], ranges: TextRange[]) {
  if (!ranges.length) return null;
  const ordered = blocks.flatMap((block) =>
    block.sentences.map((sentence) => ({ blockId: block.id, sentence })),
  );
  const byId = new Map(ordered.map((item, index) => [item.sentence.id, { ...item, index }]));
  const parts = ranges.map((range) => ({ range, entry: byId.get(range.sentence_id) }));
  let previousIndex = -1;
  let previousBlock: string | null = null;
  let text = "";
  for (const { range, entry } of parts) {
    if (
      !entry ||
      entry.index <= previousIndex ||
      range.start < 0 ||
      range.end > entry.sentence.text.length ||
      range.start >= range.end
    )
      return null;
    if (text && (entry.blockId !== previousBlock || entry.sentence.line_start !== false))
      text += "\n";
    text += entry.sentence.text.slice(range.start, range.end);
    previousIndex = entry.index;
    previousBlock = entry.blockId;
  }
  const first = parts[0];
  const last = parts[parts.length - 1];
  const before = first.entry!.sentence.text.slice(
    Math.max(0, first.range.start - 200),
    first.range.start,
  );
  const after = last.entry!.sentence.text.slice(last.range.end, last.range.end + 200);
  return {
    text,
    context: before + text + after,
    sourceSentenceId: first.range.sentence_id,
    endSentenceId: last.range.sentence_id,
    sentence: parts.length === 1 ? first.entry!.sentence : null,
    start: first.range.start,
    end: last.range.end,
  };
}
