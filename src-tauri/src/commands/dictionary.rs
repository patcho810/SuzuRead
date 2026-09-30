use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    dictionary::{DictionaryResource, LookupWordResult, TokenizeTextResult, TokenizeTextsResult},
    error::Result,
    state::AppState,
};

#[tauri::command]
pub async fn get_language_capabilities(
    state: State<'_, AppState>,
) -> Result<Vec<crate::dictionary::LanguageCapability>> {
    state.dictionaries.capabilities().await
}

#[tauri::command]
pub async fn install_local_dictionary(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<DictionaryResource>> {
    let picker = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        picker
            .dialog()
            .file()
            .add_filter("ECDICT resource", &["zip"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| crate::error::AppError::Other(e.to_string()))?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|e| crate::error::AppError::Other(e.to_string()))?;
    state
        .dictionaries
        .install_local_english(&app, &path)
        .await
        .map(Some)
}

#[tauri::command]
pub async fn list_dictionary_resources(
    state: State<'_, AppState>,
) -> Result<Vec<DictionaryResource>> {
    state.dictionaries.list_resources().await
}

#[tauri::command]
pub async fn refresh_dictionary_catalog(
    state: State<'_, AppState>,
) -> Result<Vec<DictionaryResource>> {
    state.dictionaries.refresh_catalog().await
}

#[tauri::command]
pub async fn install_dictionary(
    app: AppHandle,
    state: State<'_, AppState>,
    dictionary_id: String,
) -> Result<DictionaryResource> {
    state.dictionaries.install(&app, &dictionary_id).await
}

#[tauri::command]
pub async fn cancel_dictionary_install(
    state: State<'_, AppState>,
    dictionary_id: String,
) -> Result<bool> {
    Ok(state.dictionaries.cancel_install(&dictionary_id).await)
}

#[tauri::command]
pub async fn remove_dictionary(state: State<'_, AppState>, dictionary_id: String) -> Result<()> {
    state.dictionaries.remove(&dictionary_id).await
}

#[tauri::command]
pub async fn tokenize_text(
    state: State<'_, AppState>,
    language: String,
    text: String,
) -> Result<TokenizeTextResult> {
    state.dictionaries.tokenize(&language, &text).await
}

#[tauri::command]
pub async fn tokenize_texts(
    state: State<'_, AppState>,
    language: String,
    texts: Vec<String>,
) -> Result<TokenizeTextsResult> {
    state.dictionaries.tokenize_many(&language, &texts).await
}

#[tauri::command]
pub async fn lookup_word(
    state: State<'_, AppState>,
    language: String,
    preferred_gloss_language: String,
    surface: String,
    lemma: Option<String>,
    phonetic: Option<String>,
) -> Result<LookupWordResult> {
    state
        .dictionaries
        .lookup_word(
            &language,
            &preferred_gloss_language,
            &surface,
            lemma.as_deref(),
            phonetic.as_deref(),
        )
        .await
}
