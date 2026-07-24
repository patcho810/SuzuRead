// 包相关命令的 invoke 封装。
// 导入完全由 Rust 主导：前端只调 import_package()，不接触任何路径字符串。
import { invoke } from "@tauri-apps/api/core";
import type { Chapter, Manifest } from "../types/srpkg";

/** 一条书架记录 —— 与 db::packages::PackageRecord 对齐。 */
export interface PackageRecord {
  library_id: string; // 图书id
  manifest_package_id: string | null; //包id
  title: string; // 书标题
  authors: string[]; // 书作者
  source_lang: string; // 原语言
  target_lang: string; // 翻译语言
  cover_blob_path: string | null; // 封面路径
  added_at: string; // 添加时间
  last_opened_at: string | null; // 上次打开时间
}

/** 导入结果 —— 与 commands::package::ImportResult 对齐（serde camelCase）。 */
export interface ImportResult {
  record: PackageRecord;
  /** true 表示 checksum 命中已有包，未重复入库。 */
  alreadyExisted: boolean;
}

/**
 * 弹文件选择器导入一个 `.srpkg`。选择器在 Rust 侧拉起，前端不传路径。
 * 用户取消返回 null。
 */
export function importPackage(): Promise<ImportResult | null> {
  return invoke<ImportResult | null>("import_package");
}

/** 列出书架全部包（最近打开在前）。 */
export function listPackages(): Promise<PackageRecord[]> {
  return invoke<PackageRecord[]>("list_packages");
}

/** 打开一个包：更新最近打开时间并返回其 manifest（含章节目录）。 */
export function openPackage(libraryId: string): Promise<Manifest> {
  return invoke<Manifest>("open_package", { libraryId });
}

/** 读取指定章节正文（chapterFile 为 manifest.chapters[].file）。 */
export function loadChapter(libraryId: string, chapterFile: string): Promise<Chapter> {
  return invoke<Chapter>("load_chapter", { libraryId, chapterFile });
}

/** 从书架删除一个包（同时删掉内部存储文件）。 */
export function deletePackage(libraryId: string): Promise<void> {
  return invoke<void>("delete_package", { libraryId });
}
