import { allocateNotes, allNotesHeight, firstLinesHeight } from "./footnotes";
import type { BookPage, MeasuredNote, MeasuredUnit, PageGeometry, PlacedUnit } from "./types";

/** Invalid measurements must fail explicitly instead of causing empty-page loops. */
function positive(value: number, field: string): void {
  if (!Number.isFinite(value) || value <= 0) throw new Error(`Invalid layout ${field}: ${value}`);
}

function nonnegative(value: number, field: string): void {
  if (!Number.isFinite(value) || value < 0) throw new Error(`Invalid layout ${field}: ${value}`);
}

function validateInput(units: MeasuredUnit[], notes: MeasuredNote[], geometry: PageGeometry) {
  positive(geometry.height, "page height");
  positive(geometry.gridStep, "grid step");
  nonnegative(geometry.noteGap, "note gap");
  nonnegative(geometry.footnoteGap, "footnote gap");
  if (!(geometry.footnoteFraction > 0 && geometry.footnoteFraction < 1)) {
    throw new Error("Footnote fraction must be between 0 and 1");
  }
  const noteIds = new Set<string>();
  for (const note of notes) {
    if (noteIds.has(note.id) || !note.lines.length) throw new Error(`Invalid note: ${note.id}`);
    noteIds.add(note.id);
    let previousEnd = 0;
    for (const line of note.lines) {
      positive(line.height, "note line height");
      if (
        line.height > geometry.height ||
        !Number.isInteger(line.start) ||
        !Number.isInteger(line.end) ||
        line.start !== previousEnd ||
        line.end <= line.start
      ) {
        throw new Error(`Invalid note measurement: ${note.id}`);
      }
      previousEnd = line.end;
    }
  }
  const unitIds = new Set<string>();
  for (const unit of units) {
    if (unitIds.has(unit.id)) throw new Error(`Duplicate layout unit: ${unit.id}`);
    unitIds.add(unit.id);
    positive(unit.height, "unit height");
    nonnegative(unit.gapBefore, "unit gap");
    if (
      unit.verticalPosition !== undefined &&
      (!Number.isFinite(unit.verticalPosition) ||
        unit.verticalPosition < 0 ||
        unit.verticalPosition > 1)
    ) {
      throw new Error(`Invalid vertical position: ${unit.id}`);
    }
    for (const id of unit.noteIds) if (!noteIds.has(id)) throw new Error(`Missing note: ${id}`);
  }
}

function alignToGrid(height: number, step: number): number {
  return Math.ceil((height - 0.01) / step) * step;
}

interface PageDraft {
  units: MeasuredUnit[];
  placed: PlacedUnit[];
  height: number;
}

function emptyDraft(): PageDraft {
  return { units: [], placed: [], height: 0 };
}

/** A deterministic paginator shared by reading and editing previews. No DOM or Vue state. */
export function paginate(
  units: MeasuredUnit[],
  notes: MeasuredNote[],
  geometry: PageGeometry,
): BookPage[] {
  validateInput(units, notes, geometry);
  const byId = new Map(notes.map((note) => [note.id, note]));
  const emittedNotes = new Set<string>();
  const pages: BookPage[] = [];
  let draft = emptyDraft();

  function pageNotes(content: MeasuredUnit[]): MeasuredNote[] {
    const ids = new Set(content.flatMap((unit) => unit.noteIds));
    return [...ids].filter((id) => !emittedNotes.has(id)).map((id) => byId.get(id)!);
  }

  function noteBudget(content: MeasuredUnit[], contentHeight: number): number {
    const attached = pageNotes(content);
    if (!attached.length) return 0;
    const preferred = Math.max(
      geometry.height * geometry.footnoteFraction,
      firstLinesHeight(attached, geometry.noteGap),
    );
    return Math.min(
      preferred,
      allNotesHeight(attached, geometry.noteGap),
      geometry.height - contentHeight - geometry.footnoteGap,
    );
  }

  function append(current: PageDraft, unit: MeasuredUnit, scaleOversize = false): PageDraft | null {
    const content = [...current.units, unit];
    const attached = pageNotes(content);
    const minimumNotes = attached.length
      ? firstLinesHeight(attached, geometry.noteGap) + geometry.footnoteGap
      : 0;
    // Ordinary paragraph gaps at a page boundary are discarded. Authored empty
    // space belongs inside a measured composition and is never discarded here.
    const top = current.height + (current.units.length ? unit.gapBefore : 0);
    const usableBottom =
      Math.floor((geometry.height - minimumNotes) / geometry.gridStep) * geometry.gridStep;
    const available = usableBottom - top;
    if (available <= 0) return null;
    const scale = scaleOversize && unit.scalable ? Math.min(1, available / unit.height) : 1;
    const height = unit.height * scale;
    const bottom = alignToGrid(top + height, geometry.gridStep);
    if (bottom + minimumNotes > geometry.height + 0.01) return null;
    return {
      units: content,
      placed: [...current.placed, { unitId: unit.id, top, height, scale }],
      height: bottom,
    };
  }

  function appendAll(current: PageDraft, group: MeasuredUnit[]): PageDraft | null {
    let candidate: PageDraft | null = current;
    for (const unit of group) {
      candidate = append(candidate, unit);
      if (!candidate) return null;
    }
    return candidate;
  }

  function finishPage() {
    if (!draft.units.length) return;
    const attached = pageNotes(draft.units);
    const allocated = allocateNotes(
      attached.map((note) => ({ note, startLine: 0 })),
      noteBudget(draft.units, draft.height),
      geometry.noteGap,
      true,
    );
    const notesTop = geometry.height - allocated.height;
    if (
      draft.units[0].verticalPosition &&
      draft.units.every((unit) => unit.blockId === draft.units[0].blockId)
    ) {
      const free = notesTop - (attached.length ? geometry.footnoteGap : 0) - draft.height;
      const offset = Math.max(0, free) * draft.units[0].verticalPosition;
      draft.placed.forEach((unit) => {
        unit.top += offset;
      });
    }
    pages.push({ units: draft.placed, notes: allocated.fragments, notesTop, continuation: false });
    attached.forEach((note) => emittedNotes.add(note.id));
    let pending = allocated.pending;
    // Long notes get explicit continuation pages. No new body text is placed
    // ahead of their continuation, so reference order remains understandable.
    while (pending.length) {
      const continuation = allocateNotes(pending, geometry.height, geometry.noteGap, false);
      if (!continuation.fragments.length) throw new Error("A footnote cannot fit the page");
      pages.push({ units: [], notes: continuation.fragments, notesTop: 0, continuation: true });
      pending = continuation.pending;
    }
    draft = emptyDraft();
  }

  for (let index = 0; index < units.length;) {
    const unit = units[index];
    if (unit.breakBefore) finishPage();
    const group = [unit];
    while (index + group.length < units.length) {
      const previous = group[group.length - 1];
      const next = units[index + group.length];
      if (
        previous.breakAfter ||
        next.breakBefore ||
        (next.paragraphId !== unit.paragraphId && !previous.keepWithNext)
      )
        break;
      group.push(next);
    }
    const together = appendAll(draft, group);
    if (together) {
      draft = together;
      index += group.length;
      if (group[group.length - 1].breakAfter) finishPage();
      continue;
    }
    const onFreshPage = draft.units.length ? appendAll(emptyDraft(), group) : null;
    if (onFreshPage) {
      finishPage();
      draft = appendAll(emptyDraft(), group)!;
    } else {
      // An oversized paragraph is split once. Do not repeatedly scan the
      // remaining paragraph for each line (quadratic for very long paragraphs).
      for (const part of group) {
        let appended = append(draft, part, draft.units.length === 0);
        if (!appended && draft.units.length) {
          finishPage();
          appended = append(draft, part, true);
        }
        if (!appended) throw new Error(`Content cannot fit the page: ${part.id}`);
        draft = appended;
      }
    }
    index += group.length;
    if (group[group.length - 1].breakAfter) finishPage();
  }
  finishPage();
  return pages;
}
