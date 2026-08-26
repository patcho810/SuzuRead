// 续读进度：滚动时（防抖）记录视口顶部的块 + 块内滚动比例，打开书籍时滚回。
//
// 定位锚点是块的 data-block-id（章内稳定），比纯 scrollTop 抗字号/排版变化——
// 读者改了字号后重开，仍能回到「同一个块」而不是同一个像素位置。
import { onBeforeUnmount, ref, type Ref } from "vue";
import {
  getReadingProgress,
  saveReadingProgress,
  type ReadingProgress,
} from "../../../api/progress";

export type UseReadingProgressOptions = {
  /** 取当前滚动容器（正文 pane）。返回 null 时跳过（未挂载/切换中）。 */
  getScrollEl: () => HTMLElement | null;
  /** 取当前章节 id（保存时写入）。 */
  getChapterId: () => string | undefined;
  /** 保存失败时的回调（可选，通常静默——续读失败不该打断阅读）。 */
  onError?: (msg: string) => void;
};

/** 防抖保存间隔：滚动停下约 600ms 落盘，避免滚动中高频写库。 */
const SAVE_DEBOUNCE_MS = 600;

export function useReadingProgress(libraryId: Ref<string>, options: UseReadingProgressOptions) {
  // 打开时拉一次的已存进度；供 ReaderView 决定初始章节 + 滚动位置。
  const saved = ref<ReadingProgress | null>(null);

  // 实时阅读态（供高亮 / 进度条），跟随滚动即时更新，与落盘的 600ms 防抖解耦：
  // currentBlockId = 视口顶部的块；progress = 本章滚动百分比 [0,1]。
  const currentBlockId = ref<string | null>(null);
  const progress = ref(0);

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let rafId: number | null = null;
  let scrollEl: HTMLElement | null = null;
  let attached = false;

  /** 拉取已存进度（打开书籍时调一次）。 */
  async function loadSaved(): Promise<ReadingProgress | null> {
    try {
      saved.value = await getReadingProgress(libraryId.value);
    } catch {
      saved.value = null; // 读不到进度不影响阅读，静默。
    }
    return saved.value;
  }

  /** 找视口顶部的块：容器内最后一个「顶边已滚过容器顶」的块。返回其 id + 块内比例。 */
  function currentAnchor(): { blockId: string | null; ratio: number } {
    if (!scrollEl) return { blockId: null, ratio: 0 };
    const containerTop = scrollEl.getBoundingClientRect().top;
    const nodes = scrollEl.querySelectorAll<HTMLElement>("[data-block-id]");

    let anchor: HTMLElement | null = null;
    for (const node of nodes) {
      const top = node.getBoundingClientRect().top - containerTop;
      if (top <= 1) {
        anchor = node; // 顶边已过容器顶，是候选；继续找更靠下的。
      } else {
        break; // 第一个还在容器顶之下的块，之前那个就是当前块。
      }
    }
    // 全部块都在容器顶之下（停在最开头）→ 用首个块，比例 0。
    if (!anchor) anchor = nodes[0] ?? null;
    if (!anchor) return { blockId: null, ratio: 0 };

    const rect = anchor.getBoundingClientRect();
    const offset = containerTop - rect.top; // 已滚进该块的像素高度。
    const ratio = rect.height > 0 ? Math.min(1, Math.max(0, offset / rect.height)) : 0;
    return { blockId: anchor.dataset.blockId ?? null, ratio };
  }

  /** 立即保存当前锚点（防抖回调 / 卸载前 flush 共用）。 */
  async function saveNow() {
    const chapterId = options.getChapterId();
    if (!chapterId || !scrollEl) return;
    const { blockId, ratio } = currentAnchor();
    try {
      await saveReadingProgress(libraryId.value, chapterId, blockId, ratio);
    } catch (e) {
      options.onError?.(`保存续读位置失败：${String(e)}`);
    }
  }

  /** 刷新实时阅读态（当前块 + 章节滚动百分比）。滚动中用 rAF 节流调，便宜。 */
  function refreshLiveState() {
    if (!scrollEl) return;
    currentBlockId.value = currentAnchor().blockId;
    const max = scrollEl.scrollHeight - scrollEl.clientHeight;
    progress.value = max > 0 ? Math.min(1, Math.max(0, scrollEl.scrollTop / max)) : 0;
  }

  function onScroll() {
    // 实时态：rAF 节流，每帧至多算一次，滚动跟手。
    if (rafId === null) {
      rafId = requestAnimationFrame(() => {
        rafId = null;
        refreshLiveState();
      });
    }
    // 落盘：停下约 600ms 再写库。
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(saveNow, SAVE_DEBOUNCE_MS);
  }

  /** 开始监听滚动（章节渲染后调）。重复调用先解绑旧容器。 */
  function attach() {
    detach();
    scrollEl = options.getScrollEl();
    if (!scrollEl) return;
    scrollEl.addEventListener("scroll", onScroll, { passive: true });
    attached = true;
    refreshLiveState(); // 挂载即算一次，别等到首次滚动才有值。
  }

  function detach() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    if (scrollEl && attached) {
      scrollEl.removeEventListener("scroll", onScroll);
    }
    attached = false;
  }

  /** 滚到指定块 + 块内比例（恢复位置）。块不存在时不动。 */
  function scrollToAnchor(blockId: string | null, ratio: number) {
    const el = options.getScrollEl();
    if (!el) return;
    scrollEl = el;
    // 无块锚点 → 回章首。
    if (!blockId) {
      el.scrollTop = 0;
      return;
    }
    const target = el.querySelector<HTMLElement>(`[data-block-id="${CSS.escape(blockId)}"]`);
    if (!target) {
      el.scrollTop = 0;
      return;
    }
    const containerTop = el.getBoundingClientRect().top;
    const rect = target.getBoundingClientRect();
    const blockTop = rect.top - containerTop + el.scrollTop;
    el.scrollTop = blockTop + ratio * rect.height;
  }

  /** 跳到章首 / 章尾。用平滑滚动，落盘交给滚动事件的防抖。 */
  function jumpTo(edge: "top" | "bottom") {
    const el = options.getScrollEl();
    if (!el) return;
    scrollEl = el;
    el.scrollTo({
      top: edge === "top" ? 0 : el.scrollHeight,
      behavior: "smooth",
    });
  }

  // 卸载前 flush 一次，别丢掉最后的滚动位置。
  onBeforeUnmount(() => {
    void saveNow();
    detach();
  });

  return {
    saved,
    currentBlockId,
    progress,
    loadSaved,
    attach,
    detach,
    saveNow,
    scrollToAnchor,
    jumpTo,
  };
}
