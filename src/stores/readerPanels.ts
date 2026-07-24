import { defineStore } from "pinia";
import { reactive, watch } from "vue";

export interface ReaderPanelPreferences {
  aiOpen: boolean;
  dictionaryOpen: boolean;
  aiRatio: number;
  aiWidth: number;
}

export const DEFAULT_READER_PANELS: ReaderPanelPreferences = {
  aiOpen: true,
  dictionaryOpen: true,
  aiRatio: 55,
  aiWidth: 360,
};

const STORAGE_KEY = "suzuread.reader.panels";

function clampRatio(value: unknown): number {
  const numeric = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(numeric)) return DEFAULT_READER_PANELS.aiRatio;
  return Math.min(75, Math.max(25, Math.round(numeric)));
}

function clampWidth(value: unknown): number {
  const numeric = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(numeric)) return DEFAULT_READER_PANELS.aiWidth;
  return Math.min(520, Math.max(280, Math.round(numeric)));
}

function load(): ReaderPanelPreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_READER_PANELS };
    const parsed = JSON.parse(raw) as Partial<ReaderPanelPreferences>;
    return {
      aiOpen: typeof parsed.aiOpen === "boolean" ? parsed.aiOpen : true,
      dictionaryOpen:
        typeof parsed.dictionaryOpen === "boolean" ? parsed.dictionaryOpen : true,
      aiRatio: clampRatio(parsed.aiRatio),
      aiWidth: clampWidth(parsed.aiWidth),
    };
  } catch {
    return { ...DEFAULT_READER_PANELS };
  }
}

export const useReaderPanelsStore = defineStore("readerPanels", () => {
  const prefs = reactive(load());

  watch(
    prefs,
    (value) => {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
      } catch {
        // Storage can be unavailable. The preferences still work for this session.
      }
    },
    { deep: true },
  );

  function setRatio(value: number) {
    prefs.aiRatio = clampRatio(value);
  }

  function setAiWidth(value: number) {
    prefs.aiWidth = clampWidth(value);
  }

  function openDictionary() {
    prefs.dictionaryOpen = true;
  }

  return { prefs, setRatio, setAiWidth, openDictionary };
});
