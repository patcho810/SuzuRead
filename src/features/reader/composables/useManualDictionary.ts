import { onScopeDispose, ref, getCurrentScope } from "vue";
import { lookupWord, type DictionaryLookupEntry } from "../../../api/dictionary";
import { archiveResult, type QueryArchive } from "../../history/queryArchive";
import { newRequestId } from "../../assistant/model/chatRequest";
export function useManualDictionary(api = lookupWord, archive?: QueryArchive) {
  const status = ref<
    | "idle"
    | "loading"
    | "ok"
    | "not_found"
    | "missing_dictionary"
    | "unsupported_language"
    | "error"
  >("idle");
  const entries = ref<DictionaryLookupEntry[]>([]);
  const source = ref<string | null>(null);
  const error = ref<string | null>(null);
  let generation = 0;
  function clear() {
    generation++;
    status.value = "idle";
    entries.value = [];
    source.value = null;
    error.value = null;
  }
  async function lookup(language: string, preferredGlossLanguage: string, query: string) {
    if (!query.trim()) {
      clear();
      return;
    }
    const current = ++generation;
    const sourceSnapshot = archive?.source();
    const requestId = newRequestId();
    status.value = "loading";
    entries.value = [];
    source.value = null;
    error.value = null;
    try {
      const result = await api({
        language,
        preferredGlossLanguage,
        surface: query.trim(),
        lemma: null,
        phonetic: null,
      });
      if (current !== generation) return;
      status.value = result.status;
      if (result.status === "ok") {
        entries.value = result.entries;
        source.value = result.source ?? null;
        if (archive && sourceSnapshot)
          archiveResult(archive, {
            requestId,
            kind: "word",
            origin: "dictionary",
            text: query.trim(),
            lang: language,
            context: null,
            phonetic: result.entries[0]?.readings[0] ?? null,
            source: sourceSnapshot,
            translation: result.entries
              .map(
                (entry) =>
                  `${entry.headwords.join(" / ")}\n${entry.senses.flatMap((s) => s.glosses.map((g) => g.text)).join("\n")}`,
              )
              .join("\n\n"),
          });
      }
    } catch (cause) {
      if (current === generation) {
        status.value = "error";
        error.value = String(cause);
      }
    }
  }
  if (getCurrentScope()) onScopeDispose(() => generation++);
  return { status, entries, source, error, lookup, clear };
}
