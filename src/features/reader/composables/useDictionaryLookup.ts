import { reactive, ref } from "vue";
import { lookupWord, type DictionaryLookupEntry } from "../../../api/dictionary";
import type { Sentence, Token } from "../../../types/srpkg";

export type DictionaryLookupStatus =
  | "idle"
  | "loading"
  | "ready"
  | "not_found"
  | "missing_dictionary"
  | "unsupported_language"
  | "error";

export interface DictionaryLookupState {
  status: DictionaryLookupStatus;
  token: Token | null;
  sentence: Sentence | null;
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

export function useDictionaryLookup() {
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
    const currentRequest = ++requestId;
    Object.assign(state, {
      status: "loading" as const,
      token,
      sentence,
      entries: [],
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
          entries: state.entries,
        },
      },
      ...history.value.filter(
        (item) =>
          item.term !== state.token?.surface || item.phonetic !== state.token?.phonetic,
      ),
    ].slice(0, 50);
  }

  function restore(item: DictionaryHistoryItem) {
    requestId += 1;
    Object.assign(state, item.state, { error: null });
  }

  return { state, history, lookupToken, restore };
}
