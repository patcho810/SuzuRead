import type { GlossaryWorkspace } from "../../../api/glossaries";
import type { GlossaryEntry } from "../../../types/editor";

export interface ResolvedTerm {
  entry: GlossaryEntry;
  collectionId: string;
  collectionName: string;
}
export interface TermConflict {
  term: string;
  chosen: ResolvedTerm;
  alternatives: ResolvedTerm[];
}

/** The first linked collection wins. Different translations remain visible as conflicts. */
export function resolveGlossaries(workspace: GlossaryWorkspace) {
  const chosen = new Map<string, ResolvedTerm>();
  const conflicts = new Map<string, TermConflict>();
  for (const id of workspace.linkedIds) {
    const collection = workspace.collections.find((item) => item.id === id);
    if (!collection) continue;
    for (const entry of collection.entries) {
      const candidate = { entry, collectionId: id, collectionName: collection.name };
      const previous = chosen.get(entry.term);
      if (!previous) chosen.set(entry.term, candidate);
      else if (
        previous.entry.gloss !== entry.gloss ||
        previous.entry.reading !== entry.reading ||
        previous.entry.note !== entry.note
      ) {
        const conflict = conflicts.get(entry.term) ?? {
          term: entry.term,
          chosen: previous,
          alternatives: [],
        };
        conflict.alternatives.push(candidate);
        conflicts.set(entry.term, conflict);
      }
    }
  }
  return {
    entries: [...chosen.values()].map((item) => item.entry),
    conflicts: [...conflicts.values()],
  };
}
