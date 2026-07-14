// 应用路由。W1: 四个主区骨架页面；ReaderView 带 library_id 参数。
import { createRouter, createWebHistory, type RouteRecordRaw } from "vue-router";

const routes: RouteRecordRaw[] = [
  { path: "/", redirect: "/library" },
  {
    path: "/library",
    name: "library",
    component: () => import("../features/library/LibraryView.vue"),
  },
  {
    path: "/reader/:libraryId",
    name: "reader",
    component: () => import("../features/reader/views/ReaderView.vue"),
    props: true,
  },
  {
    path: "/projects",
    name: "projects",
    component: () => import("../features/translate/views/ProjectsView.vue"),
  },
  {
    path: "/translate/:projectId",
    name: "translate",
    component: () => import("../features/translate/views/TranslateView.vue"),
    props: true,
  },
  {
    path: "/history",
    name: "history",
    component: () => import("../features/history/HistoryView.vue"),
  },
  {
    path: "/settings",
    name: "settings",
    component: () => import("../features/settings/SettingsView.vue"),
  },
];

export const router = createRouter({
  history: createWebHistory(),
  routes,
});
