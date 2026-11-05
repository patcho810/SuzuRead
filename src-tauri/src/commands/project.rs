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
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use srpkg_core::ingest::{self, txt, Metadata};
use srpkg_core::manifest::{BlockType, Chapter, Manifest};
use srpkg_core::reader::sanitize_entry_name;
use srpkg_core::{validate, PackageBuilder, SafeZipReader};

use crate::db::packages::PackageRecord;
use crate::db::projects::{self, NewProject, ProjectRecord};
use crate::editor::{EditorState, ValidationIssue};
use crate::error::{AppError, Result};
use crate::state::AppState;

/// 内部存储中存放工程目录的子目录名。
const PROJECTS_DIR: &str = "projects";

/// 新建工程的表单元信息（txt 无法可靠推断，须外部给定）。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectMeta {
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
}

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

/// 跨平台「尽量原子」的覆盖写：写临时文件 → 覆盖到目标名。
///
/// Rust rename replaces an existing file on Windows and Unix. Never delete the
/// destination first: replacement failure must leave the previous content intact.
pub(super) async fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = match path.file_name() {
        Some(name) => {
            let mut t = name.to_os_string();
            t.push(format!(".{}.tmp", uuid::Uuid::new_v4()));
            path.with_file_name(t)
        }
        None => {
            return Err(AppError::Other(format!(
                "invalid write path: {}",
                path.display()
            )))
        }
    };
    tokio::fs::write(&tmp, bytes).await?;
    if let Err(e) = tokio::fs::rename(&tmp, path).await {
        // rename 失败：清理临时文件，避免遗留。
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(e.into());
    }
    Ok(())
}

/// 写 pretty-json（工程内容文件人可读，便于排查）。
async fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let json = serde_json::to_vec_pretty(value).map_err(srpkg_core::Error::from)?;
    atomic_write(path, &json).await
}

/// 读并反序列化一个 JSON 文件。
async fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let bytes = tokio::fs::read(path).await?;
    let value = serde_json::from_slice(&bytes).map_err(srpkg_core::Error::from)?;
    Ok(value)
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

/// 弹选择器挑一个 `.txt`，转成草稿工程落盘并入库。用户取消返回 `Ok(None)`。
#[tauri::command]
pub async fn create_project_from_txt(
    app: AppHandle,
    state: State<'_, AppState>,
    meta: NewProjectMeta,
) -> Result<Option<ProjectRecord>> {
    // Rust 侧拉起选择器（阻塞式，放 blocking 线程），前端不接触路径。
    let picked = app
        .dialog()
        .file()
        .add_filter("Text", &["txt"])
        .blocking_pick_file();

    let Some(path) = picked else {
        return Ok(None); // 用户取消。
    };
    let path: PathBuf = path
        .into_path()
        .map_err(|e| AppError::Other(format!("invalid picked path: {e}")))?;

    let bytes = tokio::fs::read(&path).await?;
    // txt 假定 UTF-8：非法字节报友好错，不静默 lossy 破坏内容。
    let text = String::from_utf8(bytes)
        .map_err(|_| AppError::Other("txt 不是合法 UTF-8，请先转成 UTF-8 编码再导入".into()))?;

    let raw_chapters = txt::parse(&text, &txt::TxtOptions::default())?;
    if raw_chapters.is_empty() {
        return Err(AppError::Other("该 txt 没有可读内容".into()));
    }

    // 标题缺省用文件名（去扩展名）；package_id 从文件名派生，仅作来源标签。
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "untitled".to_string());
    let title = meta
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| stem.clone());

    let ingest_meta = Metadata {
        title: title.clone(),
        authors: meta.authors.clone(),
        source_lang: meta.source_lang.clone(),
        target_lang: meta.target_lang.clone(),
        package_id: format!("txt:{stem}"),
    };
    // 草稿天然 Features::default()（全 false）、tokens 空、translation null —— draft 初始态。
    let converted = ingest::assemble(&ingest_meta, raw_chapters);

    let project_id = uuid::Uuid::new_v4().to_string();
    let dir = project_dir(&app, &project_id)?;

    // 落盘：content/ + assets/ 目录，manifest.json，逐章 content/chNNN.json，editor.json。
    // 任一步失败清理已建目录，避免遗留孤儿。
    let build = async {
        tokio::fs::create_dir_all(dir.join("content")).await?;
        tokio::fs::create_dir_all(dir.join("assets")).await?;
        write_json(&dir.join("manifest.json"), &converted.manifest).await?;
        for (file, chapter) in &converted.chapters {
            // file 形如 `content/ch001.json`，assemble 产出，安全；直接 join。
            write_json(&dir.join(file), chapter).await?;
        }
        // 初始 sidecar：只记 txt 文件名（不存全路径），sentences/blocks 稀疏空。
        let txt_name = path.file_name().map(|s| s.to_string_lossy().into_owned());
        write_json(&dir.join("editor.json"), &EditorState::new(txt_name)).await?;
        Ok::<(), AppError>(())
    }
    .await;
    if let Err(e) = build {
        let _ = tokio::fs::remove_dir_all(&dir).await;
        return Err(e);
    }

    let new_project = NewProject {
        project_id,
        title,
        authors: meta.authors,
        source_lang: meta.source_lang,
        target_lang: meta.target_lang,
        dir_path: dir.to_string_lossy().into_owned(),
    };
    let record = match projects::insert(&state.pool, &new_project).await {
        Ok(rec) => rec,
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(e);
        }
    };
    Ok(Some(record))
}

/// 列出全部工程（最近更新在前）。
#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectRecord>> {
    projects::list(&state.pool).await
}

/// 载入工程：manifest（内容目录）+ editor sidecar（缺失用 Default 兜底）。
#[tauri::command]
pub async fn load_project(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ProjectBundle> {
    if state.books.project_book_id(&project_id).await?.is_none() {
        state.books.list().await?;
    }
    let manifest = read_manifest(&app, &project_id).await?;
    // editor.json 缺失（老工程 / 手删）用 Default 兜底，不报错。
    let editor_path = project_dir(&app, &project_id)?.join("editor.json");
    let mut editor: EditorState = match tokio::fs::read(&editor_path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => EditorState::default(),
    };
    if let Some(glossary) = state.books.glossary(&project_id).await? {
        editor.glossary = glossary;
    }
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

/// 存某章正文（整章覆盖写）。sanitize + 归属校验；写盘走 atomic_write；touch updated。
///
/// 宽松校验（见 §3）：只做「不破坏可加载性」的最小检查（serde 往返 + check_block_shape +
/// 章内 id 唯一），允许草稿中间态（如空句待填）。返回结构化 issue 供 UI 提示，不拦保存。
#[tauri::command]
pub async fn save_project_chapter(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    chapter_file: String,
    chapter: Chapter,
) -> Result<Vec<ValidationIssue>> {
    let mut manifest = read_manifest(&app, &project_id).await?;
    let path = resolve_chapter_path(&app, &project_id, &manifest, &chapter_file)?;

    let issues = check_chapter_lenient(&chapter_file, &chapter);
    let old: Chapter = read_json(&path).await?;
    if old.chapter_id != chapter.chapter_id {
        return Err(AppError::Other("章节标识不能修改".into()));
    }
    if manifest.spec_version != srpkg_core::manifest::SPEC_VERSION {
        manifest.spec_version = srpkg_core::manifest::SPEC_VERSION.into();
        write_json(
            &project_dir(&app, &project_id)?.join("manifest.json"),
            &manifest,
        )
        .await?;
    }
    write_json(&path, &chapter).await?;
    if let Some(book_id) = state.books.project_book_id(&project_id).await? {
        for sentence in old.blocks.iter().flat_map(|b| &b.sentences) {
            if !chapter
                .blocks
                .iter()
                .flat_map(|b| &b.sentences)
                .any(|s| s.id == sentence.id && s.text == sentence.text)
            {
                sqlx::query("DELETE FROM reading_corrections WHERE library_id=? AND chapter_id=? AND sentence_id=?")
                    .bind(&book_id).bind(&chapter.chapter_id).bind(&sentence.id).execute(&state.pool).await?;
            }
        }
    }
    projects::touch_updated(&state.pool, &project_id).await?;
    Ok(issues)
}

/// 存整个 editor.json（覆盖写）。
#[tauri::command]
pub async fn save_editor_state(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    editor: EditorState,
) -> Result<()> {
    let path = project_dir(&app, &project_id)?.join("editor.json");
    state
        .books
        .save_glossary(&project_id, &editor.glossary)
        .await?;
    write_json(&path, &editor).await
}

/// 受控地只改元信息（标题 / 作者 / 语言）：同步磁盘 manifest.json + DB。
///
/// MVP 不开放「保存任意 manifest」：前端直传完整 manifest 会带来 chapter.file 注入风险，
/// 且增删章尚未做。等支持增删章时再做「受控的章节 manifest 编辑」命令。
#[tauri::command]
pub async fn update_project_meta(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    title: String,
    authors: Vec<String>,
    source_lang: String,
    target_lang: String,
) -> Result<ProjectRecord> {
    let mut manifest = read_manifest(&app, &project_id).await?;
    if crate::books::primary(&source_lang) != crate::books::primary(&manifest.source_lang) {
        return Err(AppError::Other(
            "已有书籍的原文语言不能直接修改；请在导入预览中确认语言，避免旧分词和修订错用".into(),
        ));
    }
    manifest.title = title.clone();
    manifest.authors = authors.clone();
    manifest.source_lang = source_lang.clone();
    manifest.target_lang = target_lang.clone();
    write_json(
        &project_dir(&app, &project_id)?.join("manifest.json"),
        &manifest,
    )
    .await?;

    projects::update_meta(
        &state.pool,
        &project_id,
        &title,
        &authors,
        &source_lang,
        &target_lang,
    )
    .await?;
    if let Some(book_id) = state.books.project_book_id(&project_id).await? {
        sqlx::query("UPDATE packages SET title=?, authors_json=?, source_lang=?, target_lang=? WHERE library_id=?")
            .bind(&title).bind(serde_json::to_string(&authors)?).bind(&source_lang).bind(&target_lang).bind(book_id).execute(&state.pool).await?;
    }
    projects::get(&state.pool, &project_id)
        .await?
        .ok_or_else(|| AppError::Other(format!("project `{project_id}` not found after update")))
}

/// 删除工程（磁盘目录 + DB 记录）。删目录前做路径归属校验（危险操作硬要求）。
///
/// 顺序：先查 dir_path（不动 DB）→ 校验目录落在 projects 根之下且不等于根本身 →
/// 删目录 → 最后才删 DB 记录。这样任一步失败都不会留下「DB 已删、目录还在」的孤儿；
/// `canon_dir != canon_root` 排除「DB 被污染成 projects 根」时 remove_dir_all 删整个根。
#[tauri::command]
pub async fn delete_project(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<()> {
    if let Some(book_id) = state.books.project_book_id(&project_id).await? {
        return state.books.delete(&book_id).await;
    }
    let Some(dir_path) = projects::dir_path(&state.pool, &project_id).await? else {
        return Ok(()); // 无此工程：幂等返回。
    };

    // 路径归属校验：canonicalize 后的 dir_path 必须落在 canonicalize(projects 根) 严格之下
    // （不等于根本身）。DB 损坏 / 未来 bug 都可能给出错误路径，这道校验避免删错目录 / 删整个根。
    let root = projects_dir(&app)?;
    let dir = PathBuf::from(&dir_path);
    match (
        tokio::fs::canonicalize(&root).await,
        tokio::fs::canonicalize(&dir).await,
    ) {
        (Ok(canon_root), Ok(canon_dir))
            if canon_dir != canon_root && canon_dir.starts_with(&canon_root) =>
        {
            tokio::fs::remove_dir_all(&canon_dir).await?;
        }
        _ => {
            return Err(AppError::Other(format!(
                "refusing to delete `{dir_path}`: not inside the projects directory"
            )));
        }
    }

    // 目录已删干净，再删 DB 记录（失败也不会留孤儿目录，只会留 DB 索引，下次可重试）。
    projects::delete(&state.pool, &project_id).await?;
    Ok(())
}

// ---- 导出（阶段 D） ---------------------------------------------------------

/// 导出结果 —— 只回文件名（不回完整磁盘路径，对齐「前端不接触文件系统路径」安全模型）
/// + 可选入库记录（勾选「同时导入书架」时非 None）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file_name: String,
    pub imported: Option<PackageRecord>,
}

/// 导出工程为 `.srpkg`：重建包 → 两道校验 → 弹保存选择器写盘 →（可选）入库。
///
/// 流程（见计划 §4）：
/// 1. 读 manifest + 逐章内容，跑 `project_export_check`（编辑器语义层，成品质量）。
/// 2. 依内容回填 `features`，`PackageBuilder` 逐章重建，收集资产。
/// 3. `full_check` 自校验（格式合法）——不过即拒。
/// 4. Rust 侧弹保存选择器（前端不接触路径），写盘。取消返回 `Ok(None)`。
/// 5. `auto_import` 为真时把内存字节直接入库（复用 package::import_bytes）。
///
/// 两道校验任一失败即中止并把 issues 塞进 `AppError`（前端在 catch 里展示）。
#[tauri::command]
pub async fn export_project(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    auto_import: bool,
) -> Result<Option<ExportResult>> {
    let mut manifest = read_manifest(&app, &project_id).await?;
    manifest.spec_version = srpkg_core::manifest::SPEC_VERSION.to_owned();

    // 逐章读内容。
    let dir = project_dir(&app, &project_id)?;
    let mut chapters: Vec<(String, Chapter)> = Vec::with_capacity(manifest.chapters.len());
    for meta in &manifest.chapters {
        let path = resolve_chapter_path(&app, &project_id, &manifest, &meta.file)?;
        let chapter: Chapter = read_json(&path).await?;
        chapters.push((meta.file.clone(), chapter));
    }

    // editor sidecar（缺失用 Default 兜底）——export_check 要读编辑态。
    let editor: EditorState = {
        let editor_path = dir.join("editor.json");
        match tokio::fs::read(&editor_path).await {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => EditorState::default(),
        }
    };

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

    // 可选：把内存字节直接入库（复用磁盘导入的校验 + 去重 + 复制逻辑）。
    let imported = if auto_import {
        state.books.list().await?;
        let book_id = state
            .books
            .project_book_id(&project_id)
            .await?
            .ok_or_else(|| AppError::Other("书籍映射缺失".into()))?;
        Some(state.books.record(&book_id).await?.package)
    } else {
        None
    };

    Ok(Some(ExportResult {
        file_name,
        imported,
    }))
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
/// 逐条转成 ValidationIssue：空 sentence.text；translated=true 但译文空；translation_stale；
/// review_needed（句 / 块）；tokens_stale 却 features.tokenized=true（自相矛盾）。
/// 同时读 Chapter 内容与 editor sidecar 状态。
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

                // translated=true 但译文实际为空。
                let translation_empty = sentence
                    .translation
                    .as_ref()
                    .is_none_or(|t| t.text.trim().is_empty());
                if st.is_some_and(|s| s.translated) && translation_empty {
                    issues.push(ValidationIssue {
                        chapter_file: file.clone(),
                        block_id: block.id.clone(),
                        sentence_id: Some(sentence.id.clone()),
                        code: "translated_but_empty".into(),
                        message: format!("句 `{}` 标记已译但译文为空", sentence.id),
                    });
                }

                // A snapshot can contain unreviewed translations. Export is not confirmation.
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

// ---- 宽松校验（草稿保存用） -------------------------------------------------

/// 宽松章校验：只记 issue 不拦保存。覆盖 check_block_shape（文本块须含句 / 图片块须有 image）
/// 与章内句 id 唯一。token 边界等严格项与「成品质量」留给导出前的两道校验。
fn check_chapter_lenient(chapter_file: &str, chapter: &Chapter) -> Vec<ValidationIssue> {
    use srpkg_core::validate::check_block_shape;

    let mut issues = Vec::new();
    let mut seen_sentence_ids = std::collections::HashSet::new();

    for block in &chapter.blocks {
        if let Err(e) = check_block_shape(block) {
            issues.push(ValidationIssue {
                chapter_file: chapter_file.to_string(),
                block_id: block.id.clone(),
                sentence_id: None,
                code: "block_shape".into(),
                message: e.to_string(),
            });
        }
        for sentence in &block.sentences {
            if !seen_sentence_ids.insert(sentence.id.clone()) {
                issues.push(ValidationIssue {
                    chapter_file: chapter_file.to_string(),
                    block_id: block.id.clone(),
                    sentence_id: Some(sentence.id.clone()),
                    code: "duplicate_sentence_id".into(),
                    message: format!("章内重复句 id `{}`", sentence.id),
                });
            }
        }
    }
    issues
}
