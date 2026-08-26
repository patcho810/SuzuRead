// 翻译工程命令的 invoke 封装。
// 前端只见 project_id（uuid v4），绝不接触磁盘路径（对齐安全模型）。
// 与 src-tauri/src/commands/project.rs + db/projects.rs + editor.rs 对齐（serde camelCase）。
import { invoke } from "@tauri-apps/api/core";
import type { Chapter, Manifest } from "../types/srpkg";
import type { EditorState, ValidationIssue } from "../types/editor";
import type { PackageRecord } from "./package";

/** 一条工程记录 —— 与 db::projects::ProjectRecord 对齐（不含 dir_path）。 */
export interface ProjectRecord {
  projectId: string;
  title: string;
  authors: string[];
  sourceLang: string;
  targetLang: string;
  createdAt: string;
  updatedAt: string;
}

/** 新建工程的表单元信息 —— 与 commands::project::NewProjectMeta 对齐。 */
export interface NewProjectMeta {
  /** 缺省用 txt 文件名。 */
  title: string | null;
  authors: string[];
  sourceLang: string;
  targetLang: string;
}

/** 载入工程的打包体 —— manifest（内容目录）+ editor（编辑态 sidecar）。 */
export interface ProjectBundle {
  manifest: Manifest;
  editor: EditorState;
}

/** 保存章节返回的校验问题（=ValidationIssue，宽松校验只记不拦）。 */
export type ChapterIssue = ValidationIssue;

/** 导出结果 —— 只含文件名（不含完整磁盘路径，对齐安全模型）+ 可选入库记录。 */
export interface ExportResult {
  fileName: string;
  imported: PackageRecord | null;
}

/**
 * 弹选择器挑一个 `.txt`，转成草稿工程落盘并入库。选择器在 Rust 侧拉起，前端不传路径。
 * 用户取消返回 null。
 */
export function createProjectFromTxt(meta: NewProjectMeta): Promise<ProjectRecord | null> {
  return invoke<ProjectRecord | null>("create_project_from_txt", { meta });
}

/** 列出全部工程（最近更新在前）。 */
export function listProjects(): Promise<ProjectRecord[]> {
  return invoke<ProjectRecord[]>("list_projects");
}

/** 载入工程：manifest + editor sidecar。 */
export function loadProject(projectId: string): Promise<ProjectBundle> {
  return invoke<ProjectBundle>("load_project", { projectId });
}

/** 读某章正文（chapterFile 为 manifest.chapters[].file）。 */
export function loadProjectChapter(projectId: string, chapterFile: string): Promise<Chapter> {
  return invoke<Chapter>("load_project_chapter", { projectId, chapterFile });
}

/** 存某章正文（整章覆盖写），返回宽松校验的 issue 列表（不拦保存）。 */
export function saveProjectChapter(
  projectId: string,
  chapterFile: string,
  chapter: Chapter,
): Promise<ChapterIssue[]> {
  return invoke<ChapterIssue[]>("save_project_chapter", { projectId, chapterFile, chapter });
}

/** 存整个 editor.json（覆盖写）。 */
export function saveEditorState(projectId: string, editor: EditorState): Promise<void> {
  return invoke<void>("save_editor_state", { projectId, editor });
}

/** 受控地只改元信息（标题 / 作者 / 语言），同步磁盘 manifest + DB。 */
export function updateProjectMeta(
  projectId: string,
  title: string,
  authors: string[],
  sourceLang: string,
  targetLang: string,
): Promise<ProjectRecord> {
  return invoke<ProjectRecord>("update_project_meta", {
    projectId,
    title,
    authors,
    sourceLang,
    targetLang,
  });
}

/**
 * 导出工程为 `.srpkg`（Rust 侧弹保存选择器取目标路径，前端不传路径）。
 * `autoImport` 为 true 时顺带导入书架。用户取消返回 null。
 */
export function exportProject(
  projectId: string,
  autoImport: boolean,
): Promise<ExportResult | null> {
  return invoke<ExportResult | null>("export_project", { projectId, autoImport });
}

/** 删除工程（DB 记录 + 磁盘目录）。 */
export function deleteProject(projectId: string): Promise<void> {
  return invoke<void>("delete_project", { projectId });
}
