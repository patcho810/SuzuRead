// 翻译工程命令的 invoke 封装。
// 前端只见 project_id（uuid v4），绝不接触磁盘路径（对齐安全模型）。
// 与 src-tauri/src/commands/project.rs + db/projects.rs + editor.rs 对齐（serde camelCase）。
import { invoke } from "@tauri-apps/api/core";
import type { Chapter, Manifest } from "../types/srpkg";
import type { EditorState, ValidationIssue } from "../types/editor";

/** 载入工程的打包体 —— manifest（内容目录）+ editor（编辑态 sidecar）。 */
export interface ProjectBundle {
  manifest: Manifest;
  editor: EditorState;
}

/** 保存章节返回的校验问题（=ValidationIssue，宽松校验只记不拦）。 */
export type ChapterIssue = ValidationIssue;

/** 导出结果 —— 只含文件名（不含完整磁盘路径，对齐安全模型）。 */
export interface ExportResult {
  fileName: string;
}

/** 载入工程：manifest + editor sidecar。 */
export function loadProject(projectId: string): Promise<ProjectBundle> {
  return invoke<ProjectBundle>("load_project", { projectId });
}

/** 读某章正文（chapterFile 为 manifest.chapters[].file）。 */
export function loadProjectChapter(projectId: string, chapterFile: string): Promise<Chapter> {
  return invoke<Chapter>("load_project_chapter", { projectId, chapterFile });
}

/** 存某章正文（整章覆盖写）。 */
export function saveProjectChapter(
  projectId: string,
  chapterFile: string,
  chapter: Chapter,
): Promise<unknown> {
  return invoke("save_project_chapter", { projectId, chapterFile, chapter });
}

/** 存整个 editor.json（覆盖写）。 */
export function saveEditorState(projectId: string, editor: EditorState): Promise<void> {
  return invoke<void>("save_editor_state", { projectId, editor });
}

/** 导出为 `.srpkg`（Rust 侧弹保存选择器取目标路径，前端不传路径）。用户取消返回 null。 */
export function exportProject(projectId: string): Promise<ExportResult | null> {
  return invoke<ExportResult | null>("export_project", { projectId });
}
