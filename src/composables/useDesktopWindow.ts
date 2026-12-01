import { onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createWindowControls, type WindowControlTarget } from "../ui/windowControls";
import { runCloseGuards } from "./closeGuards";

const browserFallback: WindowControlTarget = {
  minimize: async () => undefined,
  toggleMaximize: async () => undefined,
  isMaximized: async () => false,
  close: async () => undefined,
};

/**
 * 隔离 Tauri 窗口能力并为纯浏览器预览提供空实现。
 * 组件只消费稳定的窗口动作，不需要判断当前运行环境。
 */
export function useDesktopWindow() {
  const nativeWindow = "__TAURI_INTERNALS__" in window ? getCurrentWindow() : null;
  const controls = createWindowControls(nativeWindow ?? browserFallback);
  const isMaximized = ref(false);
  let unlistenResize: (() => void) | null = null;
  let unlistenClose: (() => void) | null = null;

  async function refreshMaximizedState() {
    try {
      isMaximized.value = await controls.isMaximized();
    } catch {
      isMaximized.value = false;
    }
  }

  async function minimize() {
    try {
      await controls.minimize();
    } catch {
      /* 浏览器预览或窗口销毁期间静默降级。 */
    }
  }

  async function toggleMaximize() {
    try {
      isMaximized.value = await controls.toggleMaximize();
    } catch {
      /* 同上。 */
    }
  }

  async function close() {
    try {
      await controls.close();
    } catch {
      /* 同上。 */
    }
  }

  onMounted(async () => {
    await refreshMaximizedState();
    if (!nativeWindow) return;
    try {
      // 系统快捷键和任务栏操作不会经过网页按钮，必须监听原生 resize 才能同步图标。
      unlistenResize = await nativeWindow.onResized(refreshMaximizedState);
      // 标题栏按钮与系统关闭都会发出关闭请求：先让页面保存，再决定是否真的关闭。
      unlistenClose = await nativeWindow.onCloseRequested(async (event) => {
        if (!(await runCloseGuards())) event.preventDefault();
      });
    } catch {
      /* 窗口可能正在关闭；无需让外壳因监听失败而中断。 */
    }
  });

  onBeforeUnmount(() => {
    unlistenResize?.();
    unlistenClose?.();
  });

  return { isMaximized, minimize, toggleMaximize, close };
}
