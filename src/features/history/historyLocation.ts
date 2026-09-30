import type { LocationQuery, RouteLocationRaw } from "vue-router";
import type { HistorySource } from "../../api/history";

export function historySourceRoute(source: HistorySource): RouteLocationRaw | null {
  const query = {
    chapterId: source.chapterId ?? undefined,
    chapterFile: source.chapterFile ?? undefined,
    blockId: source.blockId ?? undefined,
    sentenceId: source.sentenceId ?? undefined,
  };
  if (source.libraryId) return { name: "reader", params: { libraryId: source.libraryId }, query };
  if (source.projectId)
    return { name: "translate", params: { projectId: source.projectId }, query };
  return null;
}

export function historyLocation(query: LocationQuery) {
  const value = (key: string) => (typeof query[key] === "string" ? query[key] : null);
  return {
    chapterId: value("chapterId"),
    chapterFile: value("chapterFile"),
    blockId: value("blockId"),
    sentenceId: value("sentenceId"),
  };
}
