import type { MeasuredNote, NoteFragment } from "./types";

export interface PendingNote {
  note: MeasuredNote;
  startLine: number;
}

export function noteHeight(note: MeasuredNote, startLine = 0): number {
  return note.lines.slice(startLine).reduce((total, line) => total + line.height, 0);
}

/** Reserve one line for every marker before giving long notes the remaining space. */
export function firstLinesHeight(notes: MeasuredNote[], gap: number): number {
  return (
    notes.reduce((total, note) => total + note.lines[0].height, 0) +
    Math.max(0, notes.length - 1) * gap
  );
}

export function allNotesHeight(notes: MeasuredNote[], gap: number): number {
  return (
    notes.reduce((total, note) => total + noteHeight(note), 0) + Math.max(0, notes.length - 1) * gap
  );
}

/**
 * Produce contiguous note fragments without clipping a measured line.
 * On body pages every reference gets its first line. Continuation pages consume
 * notes in reading order; a note never disappears because its text is long.
 */
export function allocateNotes(
  pending: PendingNote[],
  capacity: number,
  gap: number,
  reserveFirstLines: boolean,
): { fragments: NoteFragment[]; pending: PendingNote[]; height: number } {
  const fragments: NoteFragment[] = [];
  const remaining: PendingNote[] = [];
  let used = 0;

  for (let index = 0; index < pending.length; index++) {
    const item = pending[index];
    const separation = fragments.length > 0 ? gap : 0;
    const later = reserveFirstLines
      ? pending
          .slice(index + 1)
          .reduce((sum, next) => sum + next.note.lines[next.startLine].height + gap, 0)
      : 0;
    let endLine = item.startLine;
    let height = 0;
    while (
      endLine < item.note.lines.length &&
      used + separation + height + item.note.lines[endLine].height + later <= capacity + 0.01
    ) {
      height += item.note.lines[endLine].height;
      endLine++;
    }
    if (endLine > item.startLine) {
      fragments.push({
        noteId: item.note.id,
        startLine: item.startLine,
        endLine,
        height,
        continued: item.startLine > 0,
        continues: endLine < item.note.lines.length,
      });
      used += separation + height;
    }
    if (endLine < item.note.lines.length) remaining.push({ note: item.note, startLine: endLine });
    if (!reserveFirstLines && endLine < item.note.lines.length) {
      remaining.push(...pending.slice(index + 1));
      break;
    }
  }
  return { fragments, pending: remaining, height: used };
}
