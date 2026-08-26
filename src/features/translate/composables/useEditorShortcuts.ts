import { onBeforeUnmount, onMounted } from "vue";

export interface EditorShortcutActions {
  undo(): void;
  redo(): void;
  save(): void;
}

/** 全局快捷键的注册与清理由同一 composable 持有，防止页面卸载后残留监听。 */
export function useEditorShortcuts(actions: EditorShortcutActions) {
  function onKeydown(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey)) return;
    const key = event.key.toLowerCase();
    if (key === "z") {
      event.preventDefault();
      if (event.shiftKey) actions.redo();
      else actions.undo();
    } else if (key === "s") {
      event.preventDefault();
      actions.save();
    }
  }

  onMounted(() => window.addEventListener("keydown", onKeydown));
  onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
}
