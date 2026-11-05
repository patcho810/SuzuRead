// 续读进度命令的 invoke 封装。
// 阅读时（防抖）保存当前章 + 块 + 滚动比例；打开书籍时取回并滚回。
import { invoke } from "@tauri-apps/api/core";
import type { TextLocation } from "../features/book-layout/model/pagePositions";

/** 一条续读记录 —— 与 db::progress::ReadingProgress 对齐（serde camelCase）。 */
export interface ReadingProgress {
  libraryId: string;
  chapterId: string;
  /** 章内块锚点；可能为空（仅记到章）。 */
  blockId: string | null;
  /** 块在视口的滚动比例 [0,1]，块内细粒度回补用。 */
  scrollRatio: number;
  sentenceId: string | null;
  textOffset: number;
  noteId: string | null;
  textKind?: "source" | "translation";
  updatedAt: string;
}

/** 保存某包的续读位置（每包一行，重复保存覆盖）。 */
export function saveReadingProgress(
  libraryId: string,
  chapterId: string,
  blockId: string | null,
  scrollRatio: number,
  location?: TextLocation,
): Promise<void> {
  return invoke<void>("save_reading_progress", {
    libraryId,
    chapterId,
    blockId,
    scrollRatio,
    location: location ?? null,
  });
}

/** 取某包的续读位置；从未保存过返回 null。 */
export function getReadingProgress(libraryId: string): Promise<ReadingProgress | null> {
  return invoke<ReadingProgress | null>("get_reading_progress", { libraryId });
}
