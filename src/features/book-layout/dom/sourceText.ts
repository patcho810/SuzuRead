import type { InlineImage, InlineMark, RubyAnnotation } from "../../../types/layout";
import type { Sentence, Token } from "../../../types/srpkg";
import type { NumberedNote } from "../model/annotations";

export interface SourceSlice {
  sentence: Sentence;
  start: number;
  end: number;
}

export interface SourceOptions {
  /** Resolves a package asset path; without it inline images show their stand-in text. */
  assetUrl?: (path: string) => string;
}

const PUNCTUATION = /^[\p{P}\p{S}\s]+$/u;

function tokenAt(tokens: Token[], start: number, end: number): Token | undefined {
  return tokens.find((token) => token.s <= start && token.e >= end);
}

function noteMarker(note: NumberedNote): HTMLElement {
  const superscript = document.createElement("sup");
  superscript.className = "book-note-marker";
  const button = document.createElement("button");
  button.type = "button";
  button.dataset.noteId = note.id;
  button.textContent = String(note.number);
  button.setAttribute("aria-label", `注释 ${note.number}`);
  superscript.append(button);
  return superscript;
}

const clampScale = (scale: number) => Math.min(3, Math.max(0.5, scale));

/** Inline styling becomes fixed class names (and one clamped size variable) on a text leaf. */
function applyMarks(node: HTMLElement, marks: InlineMark[]): void {
  for (const mark of marks) {
    switch (mark.kind) {
      case "emphasis":
        node.classList.add("mark-emphasis", `mark-emphasis--${mark.style}`);
        if (mark.filled === false) node.classList.add("mark-emphasis--open");
        break;
      case "size":
        node.classList.add("mark-size");
        node.style.setProperty("--mark-scale", String(clampScale(mark.scale)));
        break;
      case "font":
        node.classList.add(`mark-font--${mark.role}`);
        break;
      default:
        node.classList.add(`mark-${mark.kind}`);
    }
  }
}

/** Turn an image unit into an ordinary text leaf showing its stand-in text. */
function showStandIn(unit: HTMLElement, text: string): void {
  unit.classList.add("book-inline-image--text");
  unit.dataset.sourceStart = unit.dataset.imageStart;
  unit.dataset.sourceEnd = unit.dataset.imageEnd;
  delete unit.dataset.imageStart;
  delete unit.dataset.imageEnd;
  unit.textContent = text;
}

/**
 * Text-only DOM construction keeps imported book text out of innerHTML.
 *
 * Text leaves carry `data-source-start/end` and directly contain their text node (the
 * selection code relies on it). An inline image is one indivisible unit carrying
 * `data-image-start/end` instead: boundaries inside it are ignored, a note ending inside
 * it shows its marker after it, and a failed image falls back to a text leaf.
 */
export function sourceNode(
  slice: SourceSlice,
  notes: NumberedNote[],
  options: SourceOptions = {},
): HTMLElement {
  const { sentence, start, end } = slice;
  const root = document.createElement("span");
  root.className = "book-sentence";
  root.dataset.sentenceId = sentence.id;
  const images: InlineImage[] = (sentence.inline_images ?? []).filter(
    (image) => image.start < end && image.end > start,
  );
  const insideImage = (offset: number) =>
    images.find((image) => image.start < offset && offset < image.end);
  /** Where a note marker is drawn: after the image when the note ends inside one. */
  const markerAt = (offset: number) => insideImage(offset)?.end ?? offset;
  const ranges = notes.flatMap((note) =>
    note.ranges
      .filter((range) => range.sentence_id === sentence.id)
      .map((range) => ({ ...range, noteId: note.id })),
  );
  const markers = notes.filter((note) => {
    const last = note.ranges[note.ranges.length - 1];
    return last?.sentence_id === sentence.id && last.end > start && last.end <= end;
  });
  const ruby = (sentence.ruby ?? []).filter((item) => item.start >= start && item.end <= end);
  const marks = sentence.marks ?? [];
  const boundaries = new Set([start, end]);
  for (const range of [
    ...sentence.tokens.map((token) => ({ start: token.s, end: token.e })),
    ...ranges,
    ...ruby,
    ...marks,
    ...images,
  ]) {
    for (const offset of [range.start, range.end])
      if (offset > start && offset < end && !insideImage(offset)) boundaries.add(offset);
  }
  const ordered = [...boundaries].sort((a, b) => a - b);
  let rubyHost: HTMLElement | null = null;
  let currentRuby: RubyAnnotation | undefined;

  for (let index = 0; index < ordered.length - 1; index++) {
    const offset = ordered[index];
    const limit = ordered[index + 1];
    const reading = ruby.find((item) => item.start <= offset && item.end >= limit);
    if (reading !== currentRuby) {
      currentRuby = reading;
      rubyHost = reading
        ? document.createElement(reading.style === "above" ? "ruby" : "span")
        : null;
      if (rubyHost) {
        // Keep a reading and its original span on one line.
        const group = document.createElement("span");
        group.className = "book-reading-group";
        group.append(rubyHost);
        root.append(group);
      }
    }
    const text = sentence.text.slice(offset, limit);
    const image = images.find((item) => item.start <= offset && item.end >= limit);
    // An image may straddle runtime tokens; it belongs to the token holding its start.
    const token = image
      ? sentence.tokens.find((item) => item.s <= offset && item.e > offset)
      : tokenAt(sentence.tokens, offset, limit);
    const canLookup = token && !PUNCTUATION.test(token.surface);
    const node = document.createElement(canLookup ? "button" : "span");
    if (canLookup) {
      (node as HTMLButtonElement).type = "button";
      node.className = "book-token";
      node.dataset.tokenStart = String(token.s);
    }
    node.dataset.sentenceId = sentence.id;
    const activeNotes = ranges.filter((range) => range.start < limit && range.end > offset);
    if (activeNotes.length)
      node.dataset.noteRanges = JSON.stringify(activeNotes.map((range) => range.noteId));
    applyMarks(
      node,
      marks.filter((mark) => mark.start <= offset && mark.end >= limit),
    );
    if (image) {
      node.classList.add("book-inline-image");
      node.dataset.imageStart = String(offset);
      node.dataset.imageEnd = String(limit);
      if (options.assetUrl) {
        const picture = document.createElement("img");
        picture.src = options.assetUrl(image.src);
        picture.alt = text;
        picture.draggable = false;
        if (image.width && image.height)
          picture.style.aspectRatio = `${image.width} / ${image.height}`;
        picture.addEventListener("error", () => showStandIn(node, text), { once: true });
        node.append(picture);
      } else showStandIn(node, text);
    } else {
      node.dataset.sourceStart = String(offset);
      node.dataset.sourceEnd = String(limit);
      node.textContent = text;
    }
    (rubyHost ?? root).append(node);
    if (reading && limit === reading.end) {
      const annotation = document.createElement(reading.style === "above" ? "rt" : "span");
      annotation.className = "book-authored-reading";
      annotation.textContent = reading.style === "above" ? reading.text : `（${reading.text}）`;
      rubyHost!.append(annotation);
    }
    for (const note of markers) {
      if (markerAt(note.ranges[note.ranges.length - 1]!.end) === limit) {
        const host = reading && limit < reading.end ? rubyHost! : root;
        host.append(noteMarker(note));
      }
    }
  }
  return root;
}

export function wholeSentence(sentence: Sentence): SourceSlice {
  return { sentence, start: 0, end: sentence.text.length };
}
