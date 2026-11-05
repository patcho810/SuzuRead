import { reactive, ref } from "vue";
import { lookupWord, type DictionaryLookupEntry } from "../../../api/dictionary";
import type { Sentence, Token } from "../../../types/srpkg";
import { archiveResult, type QueryArchive } from "../../history/queryArchive";
import { newRequestId } from "../../assistant/model/chatRequest";

export type DictionaryLookupStatus =
  | "idle"
  | "loading"
  | "ready"
  | "not_found"
  | "missing_dictionary"
  | "unsupported_language"
  | "error";

export interface DictionaryLookupState {
  source?: string | null;
  status: DictionaryLookupStatus;
  token: Token | null;
  sentence: Sentence | null;
  context?: string | null;
  entries: DictionaryLookupEntry[];
  error: string | null;
}

export interface DictionaryHistoryItem {
  id: number;
  term: string;
  phonetic: string | null;
  summary: string;
  state: Omit<DictionaryLookupState, "error">;
}

export function useDictionaryLookup(archive?: QueryArchive) {
  const state = reactive<DictionaryLookupState>({
    status: "idle",
    token: null,
    sentence: null,
    entries: [],
    error: null,
  });
  const history = ref<DictionaryHistoryItem[]>([]);
  let requestId = 0;
  let historyId = 1;

  async function lookupToken(
    language: string,
    preferredGlossLanguage: string,
    token: Token,
    sentence: Sentence,
  ) {
    return lookup(language, preferredGlossLanguage, token, sentence, sentence.text, sentence.id);
  }

  async function lookupText(
    language: string,
    preferredGlossLanguage: string,
    text: string,
    context: string,
    sourceSentenceId: string,
  ) {
    const token: Token = {
      surface: text,
      s: 0,
      e: text.length,
      lemma: null,
      phonetic: null,
      pos: null,
    };
    return lookup(language, preferredGlossLanguage, token, null, context, sourceSentenceId);
  }

  async function lookup(
    language: string,
    preferredGlossLanguage: string,
    token: Token,
    sentence: Sentence | null,
    context: string,
    sourceSentenceId: string,
  ) {
    const currentRequest = ++requestId;
    const source = archive
      ? { ...archive.source(sourceSentenceId), sentenceId: sourceSentenceId }
      : null;
    const archiveId = newRequestId();
    Object.assign(state, {
      status: "loading" as const,
      token,
      sentence,
      context,
      entries: [],
      source: null,
      error: null,
    });
    try {
      const result = await lookupWord({
        language,
        preferredGlossLanguage,
        surface: token.surface,
        lemma: token.lemma,
        phonetic: token.phonetic,
      });
      if (currentRequest !== requestId) return;
      if (result.status === "ok") {
        state.status = "ready";
        state.entries = result.entries;
        state.source = result.source ?? null;
        const translation = result.entries
          .map(
            (entry) =>
              `${entry.headwords.join(" / ")}（${entry.readings.join(" / ")}）\n${entry.senses.map((sense) => sense.glosses.map((gloss) => gloss.text).join("；")).join("\n")}`,
          )
          .join("\n\n");
        if (archive && source && translation.trim()) {
          archiveResult(archive, {
            requestId: archiveId,
            kind: "word",
            origin: "dictionary",
            text: token.surface,
            lang: language,
            context,
            translation,
            phonetic: token.phonetic,
            source,
          });
        }
      } else {
        state.status = result.status;
      }
      addHistory();
    } catch (cause) {
      if (currentRequest !== requestId) return;
      state.status = "error";
      state.error = String(cause);
      addHistory();
    }
  }

  function addHistory() {
    if (!state.token) return;
    const firstGloss = state.entries[0]?.senses[0]?.glosses[0]?.text;
    const summary =
      firstGloss ??
      (state.status === "not_found"
        ? "未收录"
        : state.status === "missing_dictionary"
          ? "需要安装释义词典"
          : "查询失败");
    history.value = [
      {
        id: historyId++,
        term: state.token.surface,
        phonetic: state.token.phonetic,
        summary,
        state: {
          status: state.status,
          token: state.token,
          sentence: state.sentence,
          context: state.context,
          entries: state.entries,
          source: state.source,
        },
      },
      ...history.value.filter(
        (item) => item.term !== state.token?.surface || item.phonetic !== state.token?.phonetic,
      ),
    ].slice(0, 50);
  }

  function restore(item: DictionaryHistoryItem) {
    requestId += 1;
    Object.assign(state, item.state, { error: null });
  }

  return { state, history, lookupToken, lookupText, restore };
}
