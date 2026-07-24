import { ref, watch, type Ref } from "vue";
import { tokenizeTexts } from "../../../api/dictionary";
import type { Chapter, Manifest, Sentence } from "../../../types/srpkg";

export type RuntimeTokenizationStatus =
  | "idle"
  | "running"
  | "ready"
  | "missing_dictionary"
  | "unsupported_language"
  | "error";

const CHUNK_SIZE = 128;

export function useRuntimeTokenization(
  manifest: Ref<Manifest | null>,
  chapter: Ref<Chapter | null>,
) {
  const status = ref<RuntimeTokenizationStatus>("idle");
  const error = ref<string | null>(null);
  let generation = 0;

  async function prepare() {
    const currentManifest = manifest.value;
    const currentChapter = chapter.value;
    const requestGeneration = ++generation;
    error.value = null;

    if (!currentManifest || !currentChapter) {
      status.value = "idle";
      return;
    }
    if (currentManifest.features.tokenized) {
      status.value = "ready";
      return;
    }

    const targets: Sentence[] = [];
    for (const block of currentChapter.blocks) {
      if (block.type === "image") continue;
      for (const sentence of block.sentences) {
        if (sentence.tokens.length === 0 && sentence.text.trim()) targets.push(sentence);
      }
    }
    if (targets.length === 0) {
      status.value = "ready";
      return;
    }

    status.value = "running";
    try {
      for (let offset = 0; offset < targets.length; offset += CHUNK_SIZE) {
        const batch = targets.slice(offset, offset + CHUNK_SIZE);
        const result = await tokenizeTexts(
          currentManifest.source_lang,
          batch.map((sentence) => sentence.text),
        );
        if (requestGeneration !== generation || chapter.value !== currentChapter) return;
        if (result.status !== "ok") {
          status.value = result.status;
          return;
        }
        result.tokens.forEach((tokens, index) => {
          batch[index].tokens = tokens;
        });
      }
      status.value = "ready";
    } catch (cause) {
      if (requestGeneration !== generation) return;
      error.value = String(cause);
      status.value = "error";
    }
  }

  watch([manifest, chapter], () => void prepare(), { flush: "post" });

  return { status, error, prepare };
}
