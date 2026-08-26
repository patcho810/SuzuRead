import type { Component } from "vue";
import { BookOpen, Info, Languages, Library, Settings } from "@lucide/vue";

/**
 * 全局导航项数据契约定义
 */
export interface NavItem {
  /** 路由名称或高亮标识 */
  key: string;
  /** 导航展示标签名称 */
  label: string;
  /** Lucide 图标组件 */
  icon: Component;
}

/**
 * 侧边栏主导航项列表
 */
export const PRIMARY_NAV_ITEMS: NavItem[] = [
  { key: "library", label: "书架", icon: Library },
  { key: "reader", label: "阅读", icon: BookOpen },
  { key: "projects", label: "翻译工程", icon: Languages },
];

/**
 * 侧边栏底部固定设置项
 */
export const SETTINGS_NAV_ITEM: NavItem = {
  key: "settings",
  label: "设置",
  icon: Settings,
};

/** 关于页与设置并列放在侧边栏底部，避免把信息来源混进业务设置。 */
export const ABOUT_NAV_ITEM: NavItem = {
  key: "about",
  label: "关于",
  icon: Info,
};
