//! Sentence-level translation writes from the reading page.
//!
//! The reader has no editing session, so it patches single sentences instead of saving whole
//! chapters. Every write holds the project lock and decides against the file on disk, so a
//! background "fill if empty" can never overwrite what the reader typed.

use serde::Deserialize;
use srpkg_core::manifest::{Chapter, Manifest, Translation, TranslatorKind};
use srpkg_core::reader::sanitize_entry_name;

use super::BookStore;
use crate::{
    db::projects,
    editor::EditorState,
    error::{AppError, Result},
    fsutil::{read_json, read_optional, write_json},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationWrite {
    pub sentence_id: String,
    /// Blank text removes the translation, matching the translate page.
    pub text: String,
    pub translator: TranslatorKind,
    /// Skip sentences that already have a translation (background drafts).
    #[serde(default)]
    pub only_if_empty: bool,
    /// Write only while the current translation still equals this ("" = none), so an
    /// accepted suggestion lands on exactly the text the reader compared it with.
    #[serde(default)]
    pub expected: Option<String>,
}

impl BookStore {
    /// Applies the writes in order and returns the ids now holding the requested text.
    pub async fn apply_translations(
        &self,
        book_id: &str,
        chapter_file: &str,
        items: &[TranslationWrite],
    ) -> Result<Vec<String>> {
        sanitize_entry_name(chapter_file)?;
        let project_id = self.open(book_id).await?.project_id.unwrap_or_default();
        let dir = self.project_dir(&project_id)?;
        let _guard = self.lock_project(&project_id).await;
        let manifest: Manifest = read_json(&dir.join("manifest.json")).await?;
        if !manifest.chapters.iter().any(|c| c.file == chapter_file) {
            return Err(AppError::Other("章节不属于本书".into()));
        }
        let path = dir.join(chapter_file);
        let mut chapter: Chapter = read_json(&path).await?;
        let (applied, changed) = apply_to_chapter(&mut chapter, items);
        if changed {
            write_json(&path, &chapter).await?;
            projects::touch_updated(&self.pool, &project_id).await?;
        }
        Ok(applied)
    }

    /// The reader's own translation brief for this book (written on the translate page).
    pub async fn translation_brief(&self, book_id: &str) -> Result<Option<String>> {
        let dir = self.content_dir(book_id).await?;
        let editor: EditorState = read_optional(&dir.join("editor.json")).await?;
        Ok(Some(editor.translation_brief).filter(|brief| !brief.trim().is_empty()))
    }
}

/// Returns the applied ids and whether the chapter actually changed.
fn apply_to_chapter(chapter: &mut Chapter, items: &[TranslationWrite]) -> (Vec<String>, bool) {
    let mut applied = Vec::new();
    let mut changed = false;
    for item in items {
        let Some(sentence) = chapter
            .blocks
            .iter_mut()
            .flat_map(|block| block.sentences.iter_mut())
            .find(|sentence| sentence.id == item.sentence_id)
        else {
            continue;
        };
        let current = sentence
            .translation
            .as_ref()
            .map_or("", |t| t.text.as_str());
        if item.only_if_empty && !current.trim().is_empty() {
            continue;
        }
        if item
            .expected
            .as_deref()
            .is_some_and(|expected| expected != current)
        {
            continue;
        }
        let next = (!item.text.trim().is_empty()).then(|| Translation {
            text: item.text.clone(),
            translator: item.translator,
        });
        let same = match (&sentence.translation, &next) {
            (None, None) => true,
            (Some(old), Some(new)) => old.text == new.text && old.translator == new.translator,
            _ => false,
        };
        if !same {
            sentence.translation = next;
            changed = true;
        }
        applied.push(item.sentence_id.clone());
    }
    (applied, changed)
}
