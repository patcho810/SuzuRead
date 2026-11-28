// 章节数据层：打开书籍、加载/切换章节。
// 路由按 fullPath 重新挂载阅读页，所以 libraryId 在一次挂载内不会变。
import { computed, ref } from "vue";
import { loadChapter, openPackage } from "../../../api/package";
import type { Block, Chapter, Manifest } from "../../../types/srpkg";

export function useChapter(
  libraryId: string,
  options: { onError?: (msg: string) => void; onChapterLoaded?: () => void } = {},
) {
  const manifest = ref<Manifest | null>(null);
  const chapter = ref<Chapter | null>(null);
  const currentChapterFile = ref("");
  const loading = ref(true);
  const chapterLoading = ref(false);
  // Rapid chapter switching: only the latest request may land.
  let generation = 0;

  const selectedChapterMeta = computed(
    () => manifest.value?.chapters.find((ch) => ch.file === currentChapterFile.value) ?? null,
  );
  const blocks = computed<Block[]>(() => chapter.value?.blocks ?? []);

  /** Opens the package and its preferred chapter (saved progress), else the first one. */
  async function initialize(preferredChapterId?: string | null) {
    try {
      manifest.value = await openPackage(libraryId);
      const chapters = manifest.value.chapters;
      const file = (chapters.find((ch) => ch.id === preferredChapterId) ?? chapters[0])?.file;
      if (file) await load(file);
    } catch (e) {
      options.onError?.(`打开书籍失败：${String(e)}`);
    } finally {
      loading.value = false;
    }
  }

  async function load(file: string) {
    const request = ++generation;
    chapterLoading.value = true;
    try {
      const loaded = await loadChapter(libraryId, file);
      if (request !== generation) return;
      chapter.value = loaded;
      currentChapterFile.value = file;
      options.onChapterLoaded?.();
    } catch (e) {
      // The previous chapter stays on screen.
      if (request === generation) options.onError?.(`加载章节失败：${String(e)}`);
    } finally {
      if (request === generation) chapterLoading.value = false;
    }
  }

  return {
    manifest,
    chapter,
    currentChapterFile,
    loading,
    chapterLoading,
    selectedChapterMeta,
    blocks,
    initialize,
    load,
  };
}
