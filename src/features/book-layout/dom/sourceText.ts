import type { RubyAnnotation } from "../../../types/layout";
import type { Sentence, Token } from "../../../types/srpkg";
import type { NumberedNote } from "../model/annotations";

export interface SourceSlice {
  sentence: Sentence;
  start: number;
  end: number;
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

/**
 * Text-only DOM construction keeps imported book text out of innerHTML.
 * Measurement and visible pages use exactly the same inline renderer.
 */
export function sourceNode(slice: SourceSlice, notes: NumberedNote[]): HTMLElement {
  const { sentence, start, end } = slice;
  const root = document.createElement("span");
  root.className = "book-sentence";
  root.dataset.sentenceId = sentence.id;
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
  const boundaries = new Set([start, end]);
  for (const range of [
    ...sentence.tokens.map((token) => ({ start: token.s, end: token.e })),
    ...ranges,
    ...ruby,
  ]) {
    if (range.start > start && range.start < end) boundaries.add(range.start);
    if (range.end > start && range.end < end) boundaries.add(range.end);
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
        // Keep a reading and its original span on one line; splitting it would
        // lose the association when rows are reconstructed for pagination.
        const group = document.createElement("span");
        group.className = "book-reading-group";
        group.append(rubyHost);
        root.append(group);
      }
    }
    const text = sentence.text.slice(offset, limit);
    const token = tokenAt(sentence.tokens, offset, limit);
    const canLookup = token && !PUNCTUATION.test(token.surface);
    const node = document.createElement(canLookup ? "button" : "span");
    if (canLookup) {
      (node as HTMLButtonElement).type = "button";
      node.className = "book-token";
      node.dataset.tokenStart = String(token.s);
    }
    node.dataset.sourceStart = String(offset);
    node.dataset.sourceEnd = String(limit);
    node.dataset.sentenceId = sentence.id;
    const activeNotes = ranges.filter((range) => range.start < limit && range.end > offset);
    if (activeNotes.length)
      node.dataset.noteRanges = JSON.stringify(activeNotes.map((range) => range.noteId));
    node.textContent = text;
    (rubyHost ?? root).append(node);
    if (reading && limit === reading.end) {
      const annotation = document.createElement(reading.style === "above" ? "rt" : "span");
      annotation.className = "book-authored-reading";
      annotation.textContent = reading.style === "above" ? reading.text : `（${reading.text}）`;
      rubyHost!.append(annotation);
    }
    for (const note of markers) {
      if (note.ranges[note.ranges.length - 1]!.end === limit) {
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
