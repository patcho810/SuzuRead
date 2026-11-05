//! Local checkpoints are separate from book content and excluded from exports.
use crate::error::{AppError, Result};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn load_ai_workflow(
    state: State<'_, AppState>,
    project_id: String,
    chapter_file: String,
) -> Result<Option<serde_json::Value>> {
    let payload: Option<String> = sqlx::query_scalar(
        "SELECT payload FROM ai_workflows WHERE project_id=? AND chapter_file=?",
    )
    .bind(project_id)
    .bind(chapter_file)
    .fetch_optional(&state.pool)
    .await?;
    payload
        .map(|text| serde_json::from_str(&text).map_err(Into::into))
        .transpose()
}

#[tauri::command]
pub async fn save_ai_workflow(
    state: State<'_, AppState>,
    project_id: String,
    chapter_file: String,
    payload: serde_json::Value,
) -> Result<()> {
    let text = serde_json::to_string(&payload)?;
    if !payload.is_object() || text.len() > 8 * 1024 * 1024 {
        return Err(AppError::Other("AI 工作流记录过大，请分章处理".into()));
    }
    sqlx::query("INSERT INTO ai_workflows(project_id,chapter_file,payload) VALUES (?,?,?) ON CONFLICT(project_id,chapter_file) DO UPDATE SET payload=excluded.payload")
        .bind(project_id).bind(chapter_file).bind(text).execute(&state.pool).await?;
    Ok(())
}
