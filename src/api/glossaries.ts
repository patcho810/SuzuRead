import { invoke } from "@tauri-apps/api/core";

/** 一条术语：原文 → 译名（可带读音与备注）。供 AI 参考，不进 srpkg。 */
export interface GlossaryEntry {
  id: string;
  term: string;
  reading?: string | null;
  gloss: string;
  note?: string | null;
}

export interface GlossaryCollection {
  id: string;
  name: string;
  entries: GlossaryEntry[];
  revision: number;
}
export interface GlossaryWorkspace {
  collections: GlossaryCollection[];
  linkedIds: string[];
}
export const glossaryWorkspace = (libraryId: string) =>
  invoke<GlossaryWorkspace>("glossary_workspace", { libraryId });
export const saveGlossaryCollection = (collection: GlossaryCollection) =>
  invoke<GlossaryCollection>("save_glossary_collection", { collection });
export const linkBookGlossaries = (libraryId: string, collectionIds: string[]) =>
  invoke<void>("link_book_glossaries", { libraryId, collectionIds });
export const deleteGlossaryCollection = (id: string, revision: number) =>
  invoke<void>("delete_glossary_collection", { id, revision });
