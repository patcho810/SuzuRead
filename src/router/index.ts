// 应用路由配置
import { createRouter, createWebHistory, type RouteRecordRaw } from "vue-router";

declare module "vue-router" {
  interface RouteMeta {
    /** 侧边栏及顶部导航中对应高亮的 Nav Key */
    activeNav?: string;
  }
}

const routes: RouteRecordRaw[] = [
  { path: "/", redirect: "/library" },
  {
    path: "/library",
    name: "library",
    meta: { activeNav: "library" },
    component: () => import("../features/library/LibraryView.vue"),
  },
  {
    path: "/reader/:libraryId",
    name: "reader",
    meta: { activeNav: "library" },
    component: () => import("../features/reader/views/ReaderView.vue"),
    props: true,
  },
  {
    path: "/projects",
    name: "projects",
    redirect: "/library",
  },
  {
    path: "/translate/:projectId",
    name: "translate",
    meta: { activeNav: "library" },
    component: () => import("../features/translate/views/TranslateView.vue"),
    props: true,
  },
  {
    path: "/dictionary",
    name: "dictionary",
    meta: { activeNav: "dictionary" },
    component: () => import("../features/reader/views/DictionaryView.vue"),
  },
  {
    path: "/history",
    name: "history",
    meta: { activeNav: "history" },
    component: () => import("../features/history/HistoryView.vue"),
  },
  {
    path: "/settings",
    name: "settings",
    meta: { activeNav: "settings" },
    component: () => import("../features/settings/SettingsView.vue"),
  },
  {
    path: "/about",
    name: "about",
    meta: { activeNav: "about" },
    component: () => import("../features/about/AboutView.vue"),
  },
];

export const router = createRouter({
  history: createWebHistory(),
  routes,
});
