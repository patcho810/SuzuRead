import { invoke } from "@tauri-apps/api/core";
import type { PackageRecord } from "./package";
import type { Translation } from "../types/srpkg";
export type WordMode = "auto" | "sentence";
export interface BookRecord extends PackageRecord {
  bookId: string;
  projectId: string | null;
  wordMode: WordMode;
  sourceFormat: string;
}
export interface ImportPreview {
  importId: string;
  fileName: string;
  format: "txt" | "srpkg";
  title: string;
  authors: string[];
  sourceLang: string;
  targetLang: string;
  chapterCount: number;
  sentenceCount: number;
  translatedCount: number;
  hasTokens: boolean;
  hasPhonetics: boolean;
  excerpt: string;
}
export interface ImportOptions {
  title: string;
  authors: string[];
  sourceLang: string;
  targetLang: string;
  wordMode: WordMode;
}
export const listBooks = (): Promise<BookRecord[]> => invoke("list_books");
export const exportBookText = (
  bookId: string,
  format: "txt" | "markdown",
  bilingual: boolean,
): Promise<boolean> => invoke("export_book_text", { bookId, format, bilingual });
export const getBook = (bookId: string): Promise<BookRecord> => invoke("get_book", { bookId });
export const bookForProject = (projectId: string): Promise<BookRecord> =>
  invoke("book_for_project", { projectId });
export const prepareBookImport = (): Promise<ImportPreview | null> => invoke("prepare_book_import");
export const commitBookImport = (
  importId: string,
  options: ImportOptions,
): Promise<{ book: BookRecord; alreadyExisted: boolean }> =>
  invoke("commit_book_import", { importId, options });
export const cancelBookImport = (importId: string): Promise<void> =>
  invoke("cancel_book_import", { importId });
export const setBookWordMode = (bookId: string, mode: WordMode): Promise<void> =>
  invoke("set_book_word_mode", { bookId, mode });

/** One sentence-level translation write from the reading page (Rust `TranslationWrite`). */
export interface TranslationWrite {
  sentenceId: string;
  /** Blank text removes the translation. */
  text: string;
  translator: Translation["translator"];
  /** Skip sentences that already have a translation. */
  onlyIfEmpty?: boolean;
  /** Write only while the current translation equals this ("" = none). */
  expected?: string;
}
/** Returns the ids that now hold the requested text. */
export const applyTranslations = (
  bookId: string,
  chapterFile: string,
  items: TranslationWrite[],
): Promise<string[]> => invoke("apply_translations", { bookId, chapterFile, items });
