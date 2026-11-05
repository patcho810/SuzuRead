import { invoke } from "@tauri-apps/api/core";
import type { GlossaryEntry } from "../types/editor";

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
