// 关闭窗口前的保存交接。窗口关闭（标题栏按钮、Alt+F4、任务栏）不经过路由，
// 页面在这里登记与路由离开相同的守卫；任一守卫返回 false 就不关闭。
import { onBeforeUnmount, onMounted } from "vue";

type CloseGuard = () => Promise<boolean>;

const guards = new Set<CloseGuard>();

/** Registers a guard for the lifetime of the calling component. */
export function useCloseGuard(guard: CloseGuard) {
  onMounted(() => guards.add(guard));
  onBeforeUnmount(() => guards.delete(guard));
}

/** Runs every registered guard; a guard that throws never traps the user in the window. */
export async function runCloseGuards(): Promise<boolean> {
  for (const guard of [...guards]) {
    try {
      if (!(await guard())) return false;
    } catch {
      /* fall through: closing must stay possible */
    }
  }
  return true;
}
