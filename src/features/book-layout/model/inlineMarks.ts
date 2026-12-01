// Inline marks and inline images under editing. Positions are UTF-16 offsets into a
// sentence's text; see docs/plans/rich-format-import.md §2.1–2.2 and §3 for the rules.
import type { InlineImage, InlineMark } from "../../../types/layout";
import type { Sentence } from "../../../types/srpkg";
import { textChange } from "./annotations";

/** Mirror srpkg-core `limits::MAX_MARKS_PER_SENTENCE` / `MAX_INLINE_IMAGES_PER_SENTENCE`. */
export const MAX_MARKS_PER_SENTENCE = 256;
export const MAX_INLINE_IMAGES_PER_SENTENCE = 256;

export type TextChange = ReturnType<typeof textChange>;

/** Marks of one attribute never overlap; each character has at most one value per attribute. */
export function markAttribute(mark: InlineMark): string {
  return mark.kind === "sup" || mark.kind === "sub" ? "vertical" : mark.kind;
}

/** Marks with equal values merge when they touch; different values replace each other. */
function markValue(mark: InlineMark): string {
  switch (mark.kind) {
    case "emphasis":
      return `${mark.style}:${mark.filled ?? ""}`;
    case "size":
      return String(mark.scale);
    case "font":
      return mark.role;
    default:
      return mark.kind;
  }
}

interface Segment {
  start: number;
  end: number;
  mark: InlineMark;
}

/**
 * Canonical form: per attribute, non-overlapping ranges with touching equal values merged.
 * Where ranges of one attribute overlap, the one later in the input list wins. Callers that
 * move ranges first put them in their pre-move (start, end) order (see `mapMarks`), so the
 * later position wins. Empty ranges are dropped. Idempotent.
 */
export function normalizeMarks(marks: readonly InlineMark[]): InlineMark[] {
  const groups = new Map<string, InlineMark[]>();
  for (const mark of marks) {
    if (mark.end <= mark.start) continue;
    const attribute = markAttribute(mark);
    groups.set(attribute, [...(groups.get(attribute) ?? []), mark]);
  }
  const result: InlineMark[] = [];
  for (const group of groups.values()) {
    // Paint each range over the earlier ones, then join touching equal values.
    let painted: Segment[] = [];
    for (const mark of group) {
      const kept: Segment[] = [];
      for (const segment of painted) {
        if (segment.end <= mark.start || segment.start >= mark.end) kept.push(segment);
        else {
          if (segment.start < mark.start) kept.push({ ...segment, end: mark.start });
          if (segment.end > mark.end) kept.push({ ...segment, start: mark.end });
        }
      }
      kept.push({ start: mark.start, end: mark.end, mark });
      painted = kept.sort((a, b) => a.start - b.start);
    }
    for (const segment of painted) {
      const last = result[result.length - 1];
      if (
        last &&
        markAttribute(last) === markAttribute(segment.mark) &&
        last.end === segment.start &&
        markValue(last) === markValue(segment.mark)
      ) {
        last.end = segment.end;
      } else result.push({ ...segment.mark, start: segment.start, end: segment.end });
    }
  }
  return result.sort(
    (a, b) =>
      a.start - b.start || a.end - b.end || markAttribute(a).localeCompare(markAttribute(b)),
  );
}

/** Refuse an edit that would leave more marks than a package may carry. */
export function checkedMarks(marks: readonly InlineMark[]): InlineMark[] {
  const normalized = normalizeMarks(marks);
  if (normalized.length > MAX_MARKS_PER_SENTENCE)
    throw new Error(`一句最多 ${MAX_MARKS_PER_SENTENCE} 处行内样式，这次修改会超出上限。`);
  return normalized;
}

/** Refuse an edit that would leave more inline images than a package may carry. */
export function checkedImages(images: InlineImage[]): InlineImage[] {
  if (images.length > MAX_INLINE_IMAGES_PER_SENTENCE)
    throw new Error(`一句最多 ${MAX_INLINE_IMAGES_PER_SENTENCE} 张行内图片，这次修改会超出上限。`);
  return images;
}

/** Ranges in (start, end) order, stable, so list order matches position order. */
function byPosition<T extends { start: number; end: number }>(ranges: readonly T[]): T[] {
  return [...ranges].sort((a, b) => a.start - b.start || a.end - b.end);
}

/**
 * Map a range through a text change. Text typed right against either edge stays outside
 * the range; text replacing or inserted inside it joins the range.
 */
export function mapRange<T extends { start: number; end: number }>(
  range: T,
  change: TextChange,
): T {
  const replacedEnd = change.oldEnd + change.delta;
  const start =
    range.start < change.start
      ? range.start
      : range.start >= change.oldEnd
        ? range.start + change.delta
        : change.start;
  const end =
    range.end <= change.start
      ? range.end
      : range.end >= change.oldEnd
        ? range.end + change.delta
        : replacedEnd;
  return { ...range, start, end };
}

/** Marks moved through a text change, normalized; precedence follows pre-change positions. */
export function mapMarks(marks: readonly InlineMark[], change: TextChange): InlineMark[] {
  return checkedMarks(byPosition(marks).map((mark) => mapRange(mark, change)));
}

/** An edit that touches an image's stand-in text removes the image; others move it. */
export function mapImages(images: readonly InlineImage[], change: TextChange): InlineImage[] {
  return images
    .filter((image) => !(change.start < image.end && change.oldEnd > image.start))
    .map((image) =>
      image.start >= change.oldEnd
        ? { ...image, start: image.start + change.delta, end: image.end + change.delta }
        : { ...image },
    );
}

export function shiftRanges<T extends { start: number; end: number }>(
  ranges: readonly T[],
  by: number,
): T[] {
  return ranges.map((range) => ({ ...range, start: range.start + by, end: range.end + by }));
}

/** Store marks / images on a sentence, leaving the keys out when empty (like the Rust side). */
export function setInline(
  sentence: Sentence,
  marks: InlineMark[] | undefined,
  images: InlineImage[] | undefined,
): void {
  if (marks?.length) sentence.marks = marks;
  else delete sentence.marks;
  if (images?.length) sentence.inline_images = images;
  else delete sentence.inline_images;
}

/** Marks and images after replacing a sentence's whole text with `replacement`. */
export function inlineAfterTextChange(
  marks: readonly InlineMark[],
  images: readonly InlineImage[],
  text: string,
  replacement: string,
): { marks: InlineMark[]; images: InlineImage[] } {
  const change = textChange(text, replacement);
  return { marks: mapMarks(marks, change), images: mapImages(images, change) };
}

/** Split marks / images at an offset; an image straddling the offset refuses the split. */
export function splitInline(sentence: Sentence, offset: number) {
  const images = sentence.inline_images ?? [];
  if (images.some((image) => image.start < offset && image.end > offset))
    throw new Error("拆分位置在行内图片中间，请换一个位置。");
  const marks = sentence.marks ?? [];
  const clip = (start: number, end: number) =>
    marks
      .filter((mark) => mark.start < end && mark.end > start)
      .map((mark) => ({
        ...mark,
        start: Math.max(mark.start, start),
        end: Math.min(mark.end, end),
      }));
  return {
    first: { marks: clip(0, offset), images: images.filter((image) => image.end <= offset) },
    second: {
      marks: shiftRanges(clip(offset, Number.MAX_SAFE_INTEGER), -offset),
      images: shiftRanges(
        images.filter((image) => image.start >= offset),
        -offset,
      ),
    },
  };
}

/** Marks / images of sentences joined into one text, in order. */
export function joinInline(sentences: readonly Sentence[]) {
  const marks: InlineMark[] = [];
  const images: InlineImage[] = [];
  let offset = 0;
  for (const sentence of sentences) {
    marks.push(...shiftRanges(byPosition(sentence.marks ?? []), offset));
    images.push(...shiftRanges(sentence.inline_images ?? [], offset));
    offset += sentence.text.length;
  }
  return { marks: checkedMarks(marks), images: checkedImages(images) };
}
