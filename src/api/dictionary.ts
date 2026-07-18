import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Token } from "../types/srpkg";

export interface InstalledDictionary {
  dictionaryId: string;
  language: string;
  engine: string;
  version: string;
  sha256: string;
  sizeBytes: number;
  installedAt: string;
}

export interface DictionaryResource {
  id: string;
  language: string;
  displayName: string;
  engine: string;
  version: string;
  archiveUrl: string;
  archiveSha256: string;
  archiveBytes: number;
  installedBytes: number;
  licenseName: string;
  licenseUrl: string;
  installed: InstalledDictionary | null;
  updateAvailable: boolean;
}

export interface DictionaryInstallProgress {
  dictionaryId: string;
  phase: "downloading" | "verifying" | "installing" | "complete";
  downloadedBytes: number;
  totalBytes: number;
}

export type TokenizeTextResult =
  | { status: "ok"; tokens: Token[] }
  | { status: "missing_dictionary"; language: string }
  | { status: "unsupported_language"; language: string };

export function listDictionaryResources(): Promise<DictionaryResource[]> {
  return invoke("list_dictionary_resources");
}

export function refreshDictionaryCatalog(): Promise<DictionaryResource[]> {
  return invoke("refresh_dictionary_catalog");
}

export function installDictionary(dictionaryId: string): Promise<DictionaryResource> {
  return invoke("install_dictionary", { dictionaryId });
}

export function cancelDictionaryInstall(dictionaryId: string): Promise<boolean> {
  return invoke("cancel_dictionary_install", { dictionaryId });
}

export function removeDictionary(dictionaryId: string): Promise<void> {
  return invoke("remove_dictionary", { dictionaryId });
}

export function tokenizeText(language: string, text: string): Promise<TokenizeTextResult> {
  return invoke("tokenize_text", { language, text });
}

export function onDictionaryInstallProgress(
  handler: (progress: DictionaryInstallProgress) => void,
): Promise<UnlistenFn> {
  return listen<DictionaryInstallProgress>("dictionary-install-progress", (event) => {
    handler(event.payload);
  });
}
