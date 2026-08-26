import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";
import { ABOUT_NAV_ITEM, PRIMARY_NAV_ITEMS, SETTINGS_NAV_ITEM } from "../config/navigation";

/**
 * 全局导航控制 Composable (App Navigation Controller)
 * 设计考量：
 * 将导航栏元数据配置、高亮判定算法与页面跳转逻辑从 Vue UI 组件中彻底抽离。
 */
export function useAppNavigation() {
  const route = useRoute();
  const router = useRouter();

  /**
   * 为什么这样实现 (当前高亮 Nav Key 求解)：
   * 子页面（如阅读器 `/reader/:id`、翻译编辑器 `/translate/:id`）概念上归属于两大主区域（书架与工程）。
   * 采用在 router/index.ts 中声明 `meta.activeNav` 的方案，组件可直接解耦读取；
   * 避免了在导航栏手写 `if(name === 'reader') return 'library'` 式的硬编码分支，符合开闭原则（OCP）。
   */
  const activeNavKey = computed<string>(() => {
    if (typeof route.meta?.activeNav === "string") {
      return route.meta.activeNav;
    }
    return typeof route.name === "string" ? route.name : "";
  });

  /**
   * 为什么这样实现 (防重跳转)：
   * 当用户已处于当前页面时，拦截重复点击导航，避免 Vue Router 抛出 NavigationDuplicated 或污染历史栈。
   */
  async function navigateTo(targetName: string, query?: Record<string, string>) {
    if (route.name === targetName && !query) return;
    await router.push({ name: targetName, query });
  }

  return {
    primaryNavItems: PRIMARY_NAV_ITEMS,
    settingsNavItem: SETTINGS_NAV_ITEM,
    aboutNavItem: ABOUT_NAV_ITEM,
    activeNavKey,
    navigateTo,
  };
}
