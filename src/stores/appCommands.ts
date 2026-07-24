import { defineStore } from "pinia";
import { ref } from "vue";

export type AppUiCommandType = "import-books";

export interface AppUiCommand {
  id: number;
  type: AppUiCommandType;
}

export const useAppCommandsStore = defineStore("appCommands", () => {
  const pending = ref<AppUiCommand | null>(null);
  let serial = 0;

  function issue(type: AppUiCommandType) {
    pending.value = { id: ++serial, type };
  }

  function consume(id: number) {
    if (pending.value?.id === id) pending.value = null;
  }

  return { pending, issue, consume };
});
