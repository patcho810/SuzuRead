import { onScopeDispose, ref, watch, type Ref } from "vue";
import {
  getReadingProgress,
  saveReadingProgress,
  type ReadingProgress,
} from "../../../api/progress";
import type { PagePosition } from "../../book-layout/model/pagePositions";

interface ProgressOptions {
  getChapterId: () => string | undefined;
  onError?: (message: string) => void;
}

/** Snapshot the chapter together with its location, even if a later save is delayed. */
export function useReadingProgress(
  libraryId: Ref<string>,
  options: ProgressOptions,
  services = { load: getReadingProgress, save: saveReadingProgress },
) {
  const saved = ref<ReadingProgress | null>(null);
  const progress = ref(0);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending: { libraryId: string; chapterId: string; position: PagePosition } | null = null;
  let writing = Promise.resolve();
  let loadGeneration = 0;

  async function loadSaved() {
    const generation = ++loadGeneration;
    const id = libraryId.value;
    try {
      const loaded = await services.load(id);
      if (generation !== loadGeneration || id !== libraryId.value) return null;
      saved.value = loaded;
    } catch {
      if (generation !== loadGeneration || id !== libraryId.value) return null;
      saved.value = null;
    }
    return saved.value;
  }

  function saveNow(): Promise<void> {
    if (timer) clearTimeout(timer);
    timer = null;
    const snapshot = pending;
    pending = null;
    if (!snapshot) return writing;
    // Writes stay ordered across chapter changes and unmounts.
    writing = writing.then(async () => {
      try {
        await services.save(
          snapshot.libraryId,
          snapshot.chapterId,
          snapshot.position.blockId,
          0,
          snapshot.position,
        );
      } catch (cause) {
        options.onError?.(`保存续读位置失败：${String(cause)}`);
      }
    });
    return writing;
  }

  function update(position: PagePosition) {
    const chapterId = options.getChapterId();
    if (!chapterId || !position.total) return;
    progress.value = position.total > 1 ? position.page / (position.total - 1) : 1;
    pending = { libraryId: libraryId.value, chapterId, position: { ...position } };
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => void saveNow(), 600);
  }

  watch(
    libraryId,
    () => {
      loadGeneration++;
      void saveNow();
      saved.value = null;
      progress.value = 0;
    },
    { flush: "sync" },
  );
  onScopeDispose(() => {
    loadGeneration++;
    void saveNow();
  });
  return { saved, progress, loadSaved, saveNow, update };
}
