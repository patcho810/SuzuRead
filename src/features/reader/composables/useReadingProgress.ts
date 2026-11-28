import { onScopeDispose, ref, watch, type Ref } from "vue";
import {
  getReadingProgress,
  saveReadingProgress,
  type ReadingProgress,
} from "../../../api/progress";
import type { TextLocation } from "../../../types/layout";

interface ProgressOptions {
  getChapterId: () => string | undefined;
  onError?: (message: string) => void;
}

/** Debounced save of the reading location; the chapter is captured with the location. */
export function useReadingProgress(
  libraryId: Ref<string>,
  options: ProgressOptions,
  services = { load: getReadingProgress, save: saveReadingProgress },
) {
  const progress = ref(0);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending: { libraryId: string; chapterId: string; location: TextLocation } | null = null;
  let writing = Promise.resolve();

  async function loadSaved(): Promise<ReadingProgress | null> {
    try {
      return await services.load(libraryId.value);
    } catch {
      return null;
    }
  }

  function saveNow(): Promise<void> {
    if (timer) clearTimeout(timer);
    timer = null;
    const snapshot = pending;
    pending = null;
    if (!snapshot) return writing;
    // Writes stay ordered across chapter changes and unmounts.
    writing = writing.then(() =>
      services
        .save(
          snapshot.libraryId,
          snapshot.chapterId,
          snapshot.location.blockId,
          0,
          snapshot.location,
        )
        .catch((cause) => options.onError?.(`保存续读位置失败：${String(cause)}`)),
    );
    return writing;
  }

  function update(location: TextLocation, ratio: number) {
    const chapterId = options.getChapterId();
    if (!chapterId) return;
    progress.value = ratio;
    pending = { libraryId: libraryId.value, chapterId, location: { ...location } };
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => void saveNow(), 600);
  }

  watch(libraryId, () => {
    void saveNow();
    progress.value = 0;
  });
  onScopeDispose(() => void saveNow());
  return { progress, loadSaved, saveNow, update };
}
