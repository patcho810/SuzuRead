//! 包相关命令 —— 导入 / 列表 / 打开 / 读章 / 删除。
//!
//! 安全要点（见计划「包导入流程」）：
//! - 导入完全由 Rust 主导：Rust 侧弹选择器拿路径，前端从头到尾不接触路径字符串。
//! - `.srpkg` 是不可信输入：读入后先算 checksum 去重，再走 `SafeZipReader` +
//!   `validate::full_check`，通过才入库。
//! - 入库时把包**复制进** app_data_dir 的内部存储；DB 记录的是内部路径，原始文件
//!   移动或删除都不影响后续阅读。前端只见 `library_id`。

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use srpkg_core::manifest::Chapter;
use srpkg_core::{sha256_hex, validate, SafeZipReader};

use crate::db::packages::{self, NewPackage, PackageRecord};
use crate::error::{AppError, Result};
use crate::state::AppState;

/// 内部存储中存放包文件的子目录名。
const PACKAGES_DIR: &str = "packages";

/// 导入结果：新导入 or 命中已存在（去重）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub record: PackageRecord,
    /// true 表示 checksum 命中已有包，未重复入库。
    pub already_existed: bool,
}

/// 弹文件选择器让用户挑一个 `.srpkg`，校验并入库。
///
/// 前端只调 `invoke('import_package')`，不传任何路径。用户取消返回 `Ok(None)`。
#[tauri::command]
pub async fn import_package(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportResult>> {
    // Rust 侧拉起选择器；阻塞式，放到 blocking 线程避免占用异步 runtime。
    let picked = app
        .dialog()
        .file()
        .add_filter("SuzuRead package", &["srpkg"])
        .blocking_pick_file();

    let Some(path) = picked else {
        return Ok(None); // 用户取消。
    };

    let path: PathBuf = path
        .into_path()
        .map_err(|e| AppError::Other(format!("invalid picked path: {e}")))?;

    let result = import_from_path(&app, &state, &path).await?;
    Ok(Some(result))
}

/// 从磁盘路径导入一个 `.srpkg`（供选择器与拖拽共用）。
async fn import_from_path(
    app: &AppHandle,
    state: &AppState,
    path: &std::path::Path,
) -> Result<ImportResult> {
    let bytes = tokio::fs::read(path).await?;
    import_bytes(app, state, bytes).await
}

/// 从内存字节导入一个 `.srpkg`（供磁盘导入与工程导出的「同时入库」共用）。
///
/// 导出时包字节已在内存里，不必先落盘再回读——直接走这里。校验 + checksum 去重 +
/// 复制进内部存储的逻辑与磁盘导入完全一致。
pub(crate) async fn import_bytes(
    app: &AppHandle,
    state: &AppState,
    bytes: Vec<u8>,
) -> Result<ImportResult> {
    // 先算 checksum 去重：命中则直接返回已有记录，不重复入库 / 复制文件。
    let sum = sha256_hex(&bytes);
    if let Some(existing) = packages::find_by_checksum(&state.pool, &sum).await? {
        return Ok(ImportResult {
            record: existing,
            already_existed: true,
        });
    }

    // 校验：先安全打开（路径/大小防御），再完整校验内容（token 边界等）。
    let manifest = {
        let mut reader = SafeZipReader::open(bytes.clone())?;
        validate::full_check(&mut reader)?;
        reader.manifest().clone()
    };

    // 复制进内部存储：packages/<library_id>.srpkg。
    let library_id = uuid::Uuid::new_v4().to_string();
    let dir = packages_dir(app)?;
    tokio::fs::create_dir_all(&dir).await?;
    let dest = dir.join(format!("{library_id}.srpkg"));
    tokio::fs::write(&dest, &bytes).await?;

    let dest_str = dest.to_string_lossy().into_owned();
    let new_pkg = NewPackage {
        library_id,
        manifest_package_id: Some(manifest.manifest_package_id.clone()),
        file_path: dest_str,
        title: manifest.title.clone(),
        authors: manifest.authors.clone(),
        source_lang: manifest.source_lang.clone(),
        target_lang: manifest.target_lang.clone(),
        checksum: sum,
    };

    let record = match packages::insert(&state.pool, &new_pkg).await {
        Ok(rec) => rec,
        Err(e) => {
            // 入库失败：清理刚复制的文件，避免遗留孤儿。
            let _ = tokio::fs::remove_file(&dest).await;
            return Err(e);
        }
    };

    Ok(ImportResult {
        record,
        already_existed: false,
    })
}

/// 列出书架全部包（最近打开在前）。
#[tauri::command]
pub async fn list_packages(state: State<'_, AppState>) -> Result<Vec<PackageRecord>> {
    packages::list(&state.pool).await
}

/// 打开一个包：更新最近打开时间并返回其 manifest（含章节目录）。
#[tauri::command]
pub async fn open_package(
    state: State<'_, AppState>,
    library_id: String,
) -> Result<srpkg_core::manifest::Manifest> {
    let bytes = read_package_bytes(&state, &library_id).await?;
    let reader = SafeZipReader::open(bytes)?;
    let manifest = reader.manifest().clone();
    packages::touch_last_opened(&state.pool, &library_id).await?;
    Ok(manifest)
}

/// 读取指定章节正文。运行时同样走 `SafeZipReader`，不缓存解压结果到磁盘。
#[tauri::command]
pub async fn load_chapter(
    state: State<'_, AppState>,
    library_id: String,
    chapter_file: String,
) -> Result<Chapter> {
    let bytes = read_package_bytes(&state, &library_id).await?;
    let mut reader = SafeZipReader::open(bytes)?;
    let raw = reader.read_chapter_raw(&chapter_file)?;
    let chapter: Chapter = serde_json::from_slice(&raw).map_err(srpkg_core::Error::from)?;
    Ok(chapter)
}

/// 从书架删除一个包（同时删掉内部存储文件）。
#[tauri::command]
pub async fn delete_package(state: State<'_, AppState>, library_id: String) -> Result<()> {
    if let Some(path) = packages::delete(&state.pool, &library_id).await? {
        let _ = tokio::fs::remove_file(&path).await;
    }
    Ok(())
}

/// 内部存储中包目录：`<app_data_dir>/packages/`。
fn packages_dir(app: &AppHandle) -> Result<PathBuf> {
    let base = app.path().app_data_dir()?;
    Ok(base.join(PACKAGES_DIR))
}

/// 按 `library_id` 读出内部存储中的包字节。
async fn read_package_bytes(state: &AppState, library_id: &str) -> Result<Vec<u8>> {
    let path = packages::file_path(&state.pool, library_id)
        .await?
        .ok_or_else(|| AppError::Other(format!("no package with library_id `{library_id}`")))?;
    let bytes = tokio::fs::read(&path).await?;
    Ok(bytes)
}
