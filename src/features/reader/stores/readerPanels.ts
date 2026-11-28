import { defineStore } from "pinia";
import { reactive, watch } from "vue";
import { READER_PANEL_DEFAULT_WIDTH, clampReaderPanelWidth } from "../model/readerPanelSizing";

export interface ReaderPanelPreferences {
  aiOpen: boolean;
  aiWidth: number;
}

export const DEFAULT_READER_PANELS: ReaderPanelPreferences = {
  // Reading comes first: the panel opens from the top bar, or by itself when a question is asked.
  aiOpen: false,
  aiWidth: READER_PANEL_DEFAULT_WIDTH,
};

const STORAGE_KEY = "suzuread.reader.panels";

function load(): ReaderPanelPreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_READER_PANELS };
    const parsed = JSON.parse(raw) as Partial<ReaderPanelPreferences>;
    return {
      aiOpen: typeof parsed.aiOpen === "boolean" ? parsed.aiOpen : DEFAULT_READER_PANELS.aiOpen,
      aiWidth: clampReaderPanelWidth(parsed.aiWidth),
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

  function setAiWidth(value: number) {
    prefs.aiWidth = clampReaderPanelWidth(value);
  }

  return { prefs, setAiWidth };
});
