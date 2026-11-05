use crate::db::glossaries::{self, GlossaryCollection, GlossaryWorkspace};
use crate::error::Result;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn glossary_workspace(
    state: State<'_, AppState>,
    library_id: String,
) -> Result<GlossaryWorkspace> {
    glossaries::workspace(&state.pool, &library_id).await
}

#[tauri::command]
pub async fn save_glossary_collection(
    state: State<'_, AppState>,
    collection: GlossaryCollection,
) -> Result<GlossaryCollection> {
    glossaries::save(&state.pool, collection).await
}

#[tauri::command]
pub async fn link_book_glossaries(
    state: State<'_, AppState>,
    library_id: String,
    collection_ids: Vec<String>,
) -> Result<()> {
    glossaries::link(&state.pool, &library_id, &collection_ids).await
}

#[tauri::command]
pub async fn delete_glossary_collection(
    state: State<'_, AppState>,
    id: String,
    revision: i64,
) -> Result<()> {
    glossaries::delete(&state.pool, &id, revision).await
}
