import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Token } from "../types/srpkg";

export interface InstalledDictionary {
  dictionaryId: string;
  resourceKind: DictionaryResourceKind;
  language: string;
  engine: string;
  version: string;
  sha256: string;
  sizeBytes: number;
  installedAt: string;
}

export interface DictionaryResource {
  id: string;
  kind: DictionaryResourceKind;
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

export type DictionaryResourceKind = "tokenizer" | "lexicon";

export type TokenizeTextsResult =
  | { status: "ok"; tokens: Token[][] }
  | { status: "missing_dictionary"; language: string }
  | { status: "unsupported_language"; language: string };

export interface DictionaryGloss {
  language: string;
  text: string;
}

export interface DictionarySense {
  pos: string[];
  glosses: DictionaryGloss[];
}

export interface DictionaryLookupEntry {
  sequence: number;
  headwords: string[];
  readings: string[];
  common: boolean;
  matchKind: "lemma" | "surface" | "reading";
  senses: DictionarySense[];
}

export type LookupWordResult =
  | { status: "ok"; entries: DictionaryLookupEntry[]; source?: string }
  | { status: "not_found" }
  | { status: "missing_dictionary"; language: string; kind: "lexicon" }
  | { status: "unsupported_language"; language: string };

export function listDictionaryResources(): Promise<DictionaryResource[]> {
  return invoke("list_dictionary_resources");
}

export interface LanguageCapability {
  language: string;
  name: string;
  tokenizer: ResourceCapability;
  lexicon: ResourceCapability;
}
export interface ResourceCapability {
  status: "ready" | "missing" | "unsupported";
  name: string;
  resourceId: string | null;
}
export const getLanguageCapabilities = (): Promise<LanguageCapability[]> =>
  invoke("get_language_capabilities");
export const installLocalDictionary = (): Promise<DictionaryResource | null> =>
  invoke("install_local_dictionary");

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

export function tokenizeTexts(language: string, texts: string[]): Promise<TokenizeTextsResult> {
  return invoke("tokenize_texts", { language, texts });
}

export function lookupWord(input: {
  language: string;
  preferredGlossLanguage: string;
  surface: string;
  lemma: string | null;
  phonetic: string | null;
}): Promise<LookupWordResult> {
  return invoke("lookup_word", input);
}

export function onDictionaryInstallProgress(
  handler: (progress: DictionaryInstallProgress) => void,
): Promise<UnlistenFn> {
  return listen<DictionaryInstallProgress>("dictionary-install-progress", (event) => {
    handler(event.payload);
  });
}
