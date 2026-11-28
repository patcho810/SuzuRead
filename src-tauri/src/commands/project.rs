//! 翻译工程命令 —— 新建 / 列表 / 载入 / 读章 / 存章 / 存编辑态 / 改元信息 / 删除。
//!
//! 工程 = `<app_data_dir>/projects/<project_id>/`，内容文件就是 srpkg spec 2.1 的
//! `manifest.json` + `content/chNNN.json` + `assets/`（与最终包逐字节同构）；编辑器私有
//! 状态单独放 `editor.json` sidecar，导出时丢弃（见 editor.rs）。
//!
//! 安全要点（对齐 package.rs / CLAUDE.md 安全模型）：
//! - 前端只见 `project_id`（uuid v4），绝不接触磁盘路径。
//! - `chapter_file` 前端可传：读写前先 `sanitize_entry_name` + 校验 ∈ manifest.chapters，
//!   防路径注入读写工程目录外文件。
//! - 删目录前做路径归属校验（canonicalize 后 starts_with projects 根）。
//! - 覆盖写走 `atomic_write` 助手（Windows rename 目标已存在会失败，见其文档）。
//!
//! 导出命令 `export_project` 在 §4 / 阶段 D 落地，本文件先做存储 + 编辑闭环。

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use srpkg_core::manifest::{BlockType, Chapter, Manifest};
use srpkg_core::reader::sanitize_entry_name;
use srpkg_core::{validate, PackageBuilder, SafeZipReader};

use crate::db::projects;
use crate::editor::{EditorState, ValidationIssue};
use crate::error::{AppError, Result};
use crate::fsutil::{read_json, read_optional, write_json};
use crate::state::AppState;

/// 内部存储中存放工程目录的子目录名。
const PROJECTS_DIR: &str = "projects";

/// 载入工程返回的打包体：manifest（内容真相目录）+ editor（编辑态 sidecar）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBundle {
    pub manifest: Manifest,
    pub editor: EditorState,
}

// ---- 路径助手 ---------------------------------------------------------------

/// 工程根目录：`<app_data_dir>/projects/`。
fn projects_dir(app: &AppHandle) -> Result<PathBuf> {
    let base = app.path().app_data_dir()?;
    Ok(base.join(PROJECTS_DIR))
}

/// 单个工程目录：`<app_data_dir>/projects/<project_id>/`。
///
/// 安全：`project_id` 必须是合法 uuid v4。前端理论上可传任意字符串，若直接 join 带
/// 路径段的 id（如 `../../x`）就能读写工程目录外文件。uuid 校验在此单一 choke point
/// 兜死——uuid 只含十六进制与连字符，天然不含路径分隔符 / `..` / 盘符，从源头杜绝越界。
fn project_dir(app: &AppHandle, project_id: &str) -> Result<PathBuf> {
    uuid::Uuid::parse_str(project_id)
        .map_err(|_| AppError::Other(format!("invalid project id `{project_id}`")))?;
    Ok(projects_dir(app)?.join(project_id))
}

/// 校验前端传入的 `chapter_file`：过 `sanitize_entry_name` 且 ∈ manifest.chapters。
///
/// 双重防线：sanitize 挡路径逃逸（`..` / 绝对路径 / 盘符），归属校验挡「合法但不属于本工程」
/// 的路径（如另一个存在的相对文件）。返回工程内的绝对路径。
fn resolve_chapter_path(
    app: &AppHandle,
    project_id: &str,
    manifest: &Manifest,
    chapter_file: &str,
) -> Result<PathBuf> {
    sanitize_entry_name(chapter_file)
        .map_err(|_| AppError::Other(format!("unsafe chapter path `{chapter_file}`")))?;
    if !manifest.chapters.iter().any(|c| c.file == chapter_file) {
        return Err(AppError::Other(format!(
            "chapter `{chapter_file}` is not part of project `{project_id}`"
        )));
    }
    Ok(project_dir(app, project_id)?.join(chapter_file))
}

/// 读工程的 manifest.json。
async fn read_manifest(app: &AppHandle, project_id: &str) -> Result<Manifest> {
    read_json(&project_dir(app, project_id)?.join("manifest.json")).await
}

// ---- 命令 -------------------------------------------------------------------

/// 载入工程：manifest（内容目录）+ editor sidecar（缺失用 Default 兜底）。
#[tauri::command]
pub async fn load_project(app: AppHandle, project_id: String) -> Result<ProjectBundle> {
    let manifest = read_manifest(&app, &project_id).await?;
    let editor = read_optional(&project_dir(&app, &project_id)?.join("editor.json")).await?;
    Ok(ProjectBundle { manifest, editor })
}
/// 读某章正文。先 sanitize + 归属校验 chapter_file 再读（防路径注入）。
#[tauri::command]
pub async fn load_project_chapter(
    app: AppHandle,
    project_id: String,
    chapter_file: String,
) -> Result<Chapter> {
    let manifest = read_manifest(&app, &project_id).await?;
    let path = resolve_chapter_path(&app, &project_id, &manifest, &chapter_file)?;
    read_json(&path).await
}

/// 存某章正文（整章覆盖写）。章节必须属于本工程，章节标识不能被改写。
/// 格式是否完整在导出时由 `full_check` 统一把关，草稿中间态（如空句）允许保存。
#[tauri::command]
pub async fn save_project_chapter(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    chapter_file: String,
    chapter: Chapter,
) -> Result<()> {
    let manifest = read_manifest(&app, &project_id).await?;
    let path = resolve_chapter_path(&app, &project_id, &manifest, &chapter_file)?;
    let old: Chapter = read_json(&path).await?;
    if old.chapter_id != chapter.chapter_id {
        return Err(AppError::Other("章节标识不能修改".into()));
    }
    write_json(&path, &chapter).await?;
    projects::touch_updated(&state.pool, &project_id).await
}

/// 存整个 editor.json（覆盖写）。
#[tauri::command]
pub async fn save_editor_state(
    app: AppHandle,
    project_id: String,
    editor: EditorState,
) -> Result<()> {
    write_json(
        &project_dir(&app, &project_id)?.join("editor.json"),
        &editor,
    )
    .await
}
// ---- 导出（阶段 D） ---------------------------------------------------------

/// 导出结果：只回文件名，不回完整磁盘路径（前端不接触文件系统路径）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file_name: String,
}

/// 导出为 `.srpkg`：编辑语义检查 → 重建包 → 格式自检 → Rust 侧弹保存对话框写盘。
/// 检查不通过时把问题列表放进错误里，前端解析后逐条展示并可定位。用户取消返回 `Ok(None)`。
#[tauri::command]
pub async fn export_project(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Option<ExportResult>> {
    let mut manifest = read_manifest(&app, &project_id).await?;
    manifest.spec_version = srpkg_core::manifest::SPEC_VERSION.to_owned();
    let dir = project_dir(&app, &project_id)?;
    // 章节文件名来自工程自己的 manifest（导入时统一生成），直接拼接即可。
    let mut chapters: Vec<(String, Chapter)> = Vec::with_capacity(manifest.chapters.len());
    for meta in &manifest.chapters {
        chapters.push((meta.file.clone(), read_json(&dir.join(&meta.file)).await?));
    }
    let editor: EditorState = read_optional(&dir.join("editor.json")).await?;
    // features 推断：任一句非空 translation → fine_translation；任一非空 tokens → tokenized。
    // 必须在 project_export_check 之前回填：export_check 的 tokens_stale_conflict 判定读
    // manifest.features.tokenized，若先校验后推断，原 manifest tokenized=false 时会漏掉
    // 「章内已有 tokens（推断将置 tokenized=true）却又标 tokens_stale」这一自相矛盾。
    let mut fine_translation = false;
    let mut tokenized = false;
    for (_, chapter) in &chapters {
        for block in &chapter.blocks {
            for sentence in &block.sentences {
                if sentence
                    .translation
                    .as_ref()
                    .is_some_and(|t| !t.text.is_empty())
                {
                    fine_translation = true;
                }
                if !sentence.tokens.is_empty() {
                    tokenized = true;
                }
            }
        }
    }
    manifest.features.fine_translation = fine_translation;
    manifest.features.tokenized = tokenized;

    // 第一道：编辑器语义层校验（成品质量）——在 features 回填后跑，确保 tokenized 判定准确。
    let export_issues = project_export_check(&manifest, &chapters, &editor);
    if !export_issues.is_empty() {
        return Err(export_error(export_issues));
    }

    // 重建包：PackageBuilder 逐章 add_chapter，收集并写资产（草稿无图则跳过）。
    state
        .books
        .snapshot_annotations(&project_id, &mut manifest)
        .await?;
    let mut builder = PackageBuilder::new(&manifest)?;
    let mut assets: BTreeSet<String> = BTreeSet::new();
    if let Some(cover) = &manifest.cover {
        assets.insert(cover.clone());
    }
    for (file, chapter) in &chapters {
        for block in &chapter.blocks {
            if block.block_type == BlockType::Image {
                if let Some(img) = &block.image {
                    assets.insert(img.src.clone());
                }
            }
        }
        builder.add_chapter(file, chapter)?;
    }
    for asset in &assets {
        sanitize_entry_name(asset)?;
        // 资产在工程目录内（相对路径已由 sanitize + builder 内部约束）。缺文件报错，不打悬空引用包。
        let asset_path = dir.join(asset);
        let asset_bytes = tokio::fs::read(&asset_path)
            .await
            .map_err(|_| AppError::Other(format!("导出失败：缺少资产文件 `{asset}`")))?;
        builder.add_asset(asset, &asset_bytes)?;
    }
    let bytes = builder.finish()?;

    // 第二道：格式自校验（复用 srpkg-core，保证产出包运行时可安全加载）。
    {
        let mut reader = SafeZipReader::open(bytes.clone())?;
        validate::full_check(&mut reader)?;
    }

    // Rust 侧弹保存选择器取目标路径（前端不接触路径）。取消返回 Ok(None)。
    let default_name = format!("{}.srpkg", sanitize_file_name(&manifest.title));
    let picked = app
        .dialog()
        .file()
        .add_filter("SuzuRead package", &["srpkg"])
        .set_file_name(&default_name)
        .blocking_save_file();
    let Some(dest) = picked else {
        return Ok(None);
    };
    let dest: PathBuf = dest
        .into_path()
        .map_err(|e| AppError::Other(format!("invalid save path: {e}")))?;

    tokio::fs::write(&dest, &bytes).await?;
    let file_name = dest
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(default_name);

    Ok(Some(ExportResult { file_name }))
}
/// 把 issues 打包成一个 AppError，供前端在 catch 里解析展示（JSON 数组字符串）。
fn export_error(issues: Vec<ValidationIssue>) -> AppError {
    let json = serde_json::to_string(&issues).unwrap_or_else(|_| "[]".into());
    AppError::Other(format!("导出校验未通过：{json}"))
}

/// 文件名净化：去掉路径分隔符与非法字符，避免标题里带 `/` 等破坏保存对话框默认名。
fn sanitize_file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if r#"/\:*?"<>|"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

/// 导出前的编辑器语义层校验（成品质量）——`full_check` 管不到的编辑器语义都在这拦。
///
/// 逐条转成 ValidationIssue：空原文；tokens_stale 却声明 features.tokenized（自相矛盾）。
fn project_export_check(
    manifest: &Manifest,
    chapters: &[(String, Chapter)],
    editor: &EditorState,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    for (file, chapter) in chapters {
        for block in &chapter.blocks {
            for sentence in &block.sentences {
                // 空原文（草稿中间态，导出前必须补齐）。
                if sentence.text.trim().is_empty() {
                    issues.push(ValidationIssue {
                        chapter_file: file.clone(),
                        block_id: block.id.clone(),
                        sentence_id: Some(sentence.id.clone()),
                        code: "empty_sentence_text".into(),
                        message: format!("句 `{}` 原文为空", sentence.id),
                    });
                }

                let st = editor.sentences.get(&sentence.id);
                // tokens_stale 却声明 tokenized：自相矛盾。
                if manifest.features.tokenized && st.is_some_and(|s| s.tokens_stale) {
                    issues.push(ValidationIssue {
                        chapter_file: file.clone(),
                        block_id: block.id.clone(),
                        sentence_id: Some(sentence.id.clone()),
                        code: "tokens_stale_conflict".into(),
                        message: format!("句 `{}` 分词已失效，与 tokenized 特性矛盾", sentence.id),
                    });
                }
            }
        }
    }

    issues
}
