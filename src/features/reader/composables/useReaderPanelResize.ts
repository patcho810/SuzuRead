import { onBeforeUnmount, ref, type Ref } from "vue";
import { READER_PANEL_KEYBOARD_STEP, clampReaderPanelWidth } from "../model/readerPanelSizing";

interface ReaderPanelResizeOptions {
  width: Ref<number>;
  setWidth: (value: number) => void;
}

/**
 * 只处理 AI 面板（在阅读页左侧，拖拽条在右缘）的拖拽/键盘尺寸调整，不持有面板开关或持久化状态。
 * 尺寸提交回父层后由 readerPanels store 保存，避免组件同时承担布局和状态职责。
 */
export function useReaderPanelResize({ width, setWidth }: ReaderPanelResizeOptions) {
  const previewWidth = ref(width.value);
  let dragging = false;
  let startX = 0;
  let startWidth = 0;

  function move(event: PointerEvent) {
    if (!dragging) return;
    previewWidth.value = clampReaderPanelWidth(startWidth + event.clientX - startX);
    document.documentElement.style.cursor = "col-resize";
  }

  function stop() {
    if (!dragging) return;
    dragging = false;
    setWidth(previewWidth.value);
    document.documentElement.style.cursor = "";
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", stop);
  }

  function start(event: PointerEvent) {
    event.preventDefault();
    dragging = true;
    startX = event.clientX;
    startWidth = width.value;
    previewWidth.value = width.value;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  }

  function resizeWithKeyboard(event: KeyboardEvent) {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const delta =
      event.key === "ArrowRight" ? READER_PANEL_KEYBOARD_STEP : -READER_PANEL_KEYBOARD_STEP;
    setWidth(clampReaderPanelWidth(width.value + delta));
  }

  onBeforeUnmount(() => {
    // 即使组件在拖拽中被卸载，也要移除全局监听并恢复光标。
    if (dragging) stop();
    document.documentElement.style.cursor = "";
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", stop);
  });

  return { previewWidth, start, stop, resizeWithKeyboard };
}
