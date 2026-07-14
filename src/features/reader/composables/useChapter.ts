// 章节数据层：打开书籍、加载/切换章节、派生标题与状态。
// 从 ReaderView 里剥出来的「数据」关注点——组件只管摆放 UI，加载逻辑集中在这里。
import { computed, ref, watch, type Ref } from "vue";
import { loadChapter, openPackage } from "../../../api/package";
import type { Block, Chapter, Manifest } from "../../../types/srpkg";

export type UseChapterOptions = {
  /** 出错时的回调（通常接 naive-ui 的 message.error）。 */
  onError?: (msg: string) => void;
  /** 章节切换成功后回调（供会话层重置等）。 */
  onChapterLoaded?: () => void;
};

export function useChapter(libraryId: Ref<string>, options: UseChapterOptions = {}) {
  const manifest = ref<Manifest | null>(null);
  const chapter = ref<Chapter | null>(null);
  const currentChapterFile = ref("");
  const loading = ref(true);
  const chapterLoading = ref(false);

  const selectedChapterMeta = computed(
    () => manifest.value?.chapters.find((ch) => ch.file === currentChapterFile.value) ?? null
  );

  const titleText = computed(() => {
    const chapterTitle = selectedChapterMeta.value?.title ?? "阅读";
    return manifest.value ? `${chapterTitle} · ${manifest.value.title}` : chapterTitle;
  });

  const blocks = computed<Block[]>(() => chapter.value?.blocks ?? []);

  // 首章优先级：已存续读章节（preferredChapterId）> manifest 第一章。
  // 传入的章节 id 若在目录里找不到（包更新致章节增删），回退第一章。
  async function initialize(preferredChapterId?: string | null) {
    loading.value = true;
    try {
      manifest.value = await openPackage(libraryId.value);
      const preferred = preferredChapterId
        ? manifest.value.chapters.find((ch) => ch.id === preferredChapterId)
        : undefined;
      currentChapterFile.value =
        preferred?.file ?? manifest.value.chapters[0]?.file ?? "";
      if (currentChapterFile.value) {
        await loadSelectedChapter();
      }
    } catch (e) {
      options.onError?.(`打开书籍失败：${String(e)}`);
    } finally {
      loading.value = false;
    }
  }

  async function loadSelectedChapter() {
    if (!currentChapterFile.value) {
      chapter.value = null;
      return;
    }
    chapterLoading.value = true;
    try {
      chapter.value = await loadChapter(libraryId.value, currentChapterFile.value);
      options.onChapterLoaded?.();
    } catch (e) {
      options.onError?.(`加载章节失败：${String(e)}`);
    } finally {
      chapterLoading.value = false;
    }
  }

  // 章节文件切换时重新加载（首章由 initialize 直接加载，这里只管后续切换）。
  watch(currentChapterFile, async (file, oldFile) => {
    if (file && oldFile && file !== oldFile) {
      await loadSelectedChapter();
    }
  });

  return {
    manifest,
    chapter,
    currentChapterFile,
    loading,
    chapterLoading,
    selectedChapterMeta,
    titleText,
    blocks,
    initialize,
    loadSelectedChapter,
  };
}
