import type { InjectionKey, Ref } from "vue";

/** What the canvas can ask of a mounted sentence row. */
export interface RowApi {
  /** Push the row's draft translation to the session (no-op when unchanged). */
  commit(): void;
  focus(caret: "start" | "end"): void;
  element(): HTMLElement | null;
}

/** Shared by the canvas, its lazily rendered sections and their rows. */
export interface CanvasContext {
  /** The scroll container; sections observe their visibility against it. */
  root: Ref<HTMLElement | null>;
  /** Rows currently mounted, by sentence id. */
  rows: Map<string, RowApi>;
  /** A section that must stay rendered (e.g. the one being navigated to). */
  forcedSection: Ref<number | null>;
  /** Running average used to size sections that have not been rendered yet. */
  rowHeight: Ref<number>;
}

export const canvasKey: InjectionKey<CanvasContext> = Symbol("translation-canvas");
