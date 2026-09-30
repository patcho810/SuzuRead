import { invoke } from "@tauri-apps/api/core";

export interface BookTerm {
  id: number;
  term: string;
  reading: string | null;
  gloss: string;
  note: string | null;
}
export interface BookTermInput extends Omit<BookTerm, "id"> {
  id: number | null;
}
export interface ReadingCorrection {
  id: number;
  chapterId: string;
  sentenceId: string;
  s: number;
  e: number;
  surface: string;
  reading: string;
}
export interface CorrectionInput extends Omit<ReadingCorrection, "id"> {
  chapterFile: string;
}
export interface BookReadings {
  terms: BookTerm[];
  corrections: ReadingCorrection[];
}

export const getBookReadings = (libraryId: string): Promise<BookReadings> =>
  invoke("get_book_readings", { libraryId });
export const saveBookTerm = (libraryId: string, input: BookTermInput): Promise<BookReadings> =>
  invoke("save_book_term", { libraryId, input });
export const deleteBookTerm = (libraryId: string, id: number): Promise<BookReadings> =>
  invoke("delete_book_term", { libraryId, id });
export const saveReadingCorrection = (
  libraryId: string,
  input: CorrectionInput,
): Promise<BookReadings> => invoke("save_reading_correction", { libraryId, input });
export const deleteReadingCorrection = (libraryId: string, id: number): Promise<BookReadings> =>
  invoke("delete_reading_correction", { libraryId, id });
