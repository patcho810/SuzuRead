//! 读音修订命令：原文位置由后端对照书包验证，客户端不提供磁盘路径。
use crate::{
    db::readings::{self, BookReadings, BookTermInput, CorrectionInput},
    error::{AppError, Result},
    state::AppState,
};
use srpkg_core::manifest::Chapter;
use tauri::State;

#[tauri::command]
pub async fn get_book_readings(
    state: State<'_, AppState>,
    library_id: String,
) -> Result<BookReadings> {
    readings::get(&state.pool, &library_id).await
}

#[tauri::command]
pub async fn save_book_term(
    state: State<'_, AppState>,
    library_id: String,
    input: BookTermInput,
) -> Result<BookReadings> {
    readings::save_term(&state.pool, &library_id, input).await?;
    readings::get(&state.pool, &library_id).await
}

#[tauri::command]
pub async fn delete_book_term(
    state: State<'_, AppState>,
    library_id: String,
    id: i64,
) -> Result<BookReadings> {
    readings::delete_term(&state.pool, &library_id, id).await?;
    readings::get(&state.pool, &library_id).await
}

#[tauri::command]
pub async fn save_reading_correction(
    state: State<'_, AppState>,
    library_id: String,
    input: CorrectionInput,
) -> Result<BookReadings> {
    let manifest = state.books.manifest(&library_id).await?;
    if !manifest
        .chapters
        .iter()
        .any(|ch| ch.id == input.chapter_id && ch.file == input.chapter_file)
    {
        return Err(AppError::Other("章节位置已失效，请重新打开章节".into()));
    }
    let chapter = state
        .books
        .chapter(&library_id, &input.chapter_file)
        .await?;
    validate_location(&chapter, &input)?;
    readings::save_correction(&state.pool, &library_id, &input).await?;
    readings::get(&state.pool, &library_id).await
}

fn validate_location(chapter: &Chapter, input: &CorrectionInput) -> Result<()> {
    let sentence = chapter
        .blocks
        .iter()
        .flat_map(|block| &block.sentences)
        .find(|s| s.id == input.sentence_id);
    let valid = sentence
        .filter(|_| chapter.chapter_id == input.chapter_id && input.s < input.e)
        .is_some_and(|sentence| {
            let utf16: Vec<u16> = sentence.text.encode_utf16().collect();
            utf16
                .get(input.s as usize..input.e as usize)
                .and_then(|span| String::from_utf16(span).ok())
                .is_some_and(|text| text == input.surface)
        });
    if !valid {
        return Err(AppError::Other(
            "原文与词语位置不匹配，请重新选择词语".into(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_reading_correction(
    state: State<'_, AppState>,
    library_id: String,
    id: i64,
) -> Result<BookReadings> {
    readings::delete_correction(&state.pool, &library_id, id).await?;
    readings::get(&state.pool, &library_id).await
}
