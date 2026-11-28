import { invoke } from "@tauri-apps/api/core";

export type HistoryKind = "word" | "sentence" | "question";
export interface HistorySource {
  libraryId: string | null;
  projectId: string | null;
  sourceTitle: string | null;
  chapterId: string | null;
  chapterTitle: string | null;
  chapterFile: string | null;
  blockId: string | null;
  sentenceId: string | null;
}

export interface NewHistory {
  requestId: string;
  kind: HistoryKind;
  origin: "ai" | "dictionary";
  text: string;
  lang: string;
  context: string | null;
  translation: string;
  phonetic: string | null;
  source: HistorySource;
}

export interface HistoryRecord extends HistorySource {
  id: number;
  kind: HistoryKind;
  origin: "ai" | "dictionary";
  text: string;
  lang: string;
  context: string | null;
  translation: string | null;
  phonetic: string | null;
  createdAt: string;
}

export interface HistoryFilter {
  query?: string;
  kind?: HistoryKind;
  origin?: "ai" | "dictionary";
  beforeId?: number;
}

export interface HistoryPage {
  items: HistoryRecord[];
  nextCursor: number | null;
}

export function recordQueryHistory(input: NewHistory): Promise<void> {
  return invoke("record_query_history", { input });
}

export function listQueryHistory(filter: HistoryFilter): Promise<HistoryPage> {
  return invoke("list_query_history", { filter });
}

export function deleteQueryHistory(id: number): Promise<void> {
  return invoke("delete_query_history", { id });
}
