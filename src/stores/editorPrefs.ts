// 翻译编辑区自己的显示偏好，与阅读排版（readingTypography）互不影响。
import { defineStore } from "pinia";
import { ref, watch } from "vue";

export const EDITOR_FONT_RANGE = { min: 13, max: 26, step: 1 };
const DEFAULT_FONT_SIZE = 17;
const STORAGE_KEY = "suzuread.editor.fontSize";

function load(): number {
  try {
    const saved = Number(localStorage.getItem(STORAGE_KEY));
    const { min, max } = EDITOR_FONT_RANGE;
    return saved >= min && saved <= max ? saved : DEFAULT_FONT_SIZE;
  } catch {
    return DEFAULT_FONT_SIZE;
  }
}

export const useEditorPrefsStore = defineStore("editorPrefs", () => {
  /** 原文字号（px）；译文按比例略小。 */
  const fontSize = ref(load());
  watch(fontSize, (value) => {
    try {
      localStorage.setItem(STORAGE_KEY, String(value));
    } catch {
      // 存不下就只在本次会话内生效。
    }
  });
  return { fontSize };
});
