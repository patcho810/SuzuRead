use super::*;

impl BookStore {
    /// Dictionary corrections remain portable. AI glossaries and editor state stay local;
    /// authored ruby and notes are already part of each chapter.
    pub async fn snapshot_annotations(
        &self,
        project_id: &str,
        manifest: &mut Manifest,
    ) -> Result<()> {
        let corrections = if let Some(id) = self.project_book_id(project_id).await? {
            readings::get(&self.pool, &id).await?.corrections
        } else {
            vec![]
        };
        if !manifest.extensions.is_object() {
            manifest.extensions = serde_json::json!({});
        }
        if !manifest.extensions["suzuread"].is_object() {
            manifest.extensions["suzuread"] = serde_json::json!({});
        }
        manifest.extensions["suzuread"]["schemaVersion"] = serde_json::json!(1);
        manifest.extensions["suzuread"]["bookReadings"] =
            serde_json::json!({"terms":[],"corrections":corrections});
        Ok(())
    }
}

pub(super) fn imported_annotations(
    draft: &Draft,
    language_changed: bool,
) -> Result<readings::BookReadings> {
    let Some(extension) = draft.manifest.extensions.get("suzuread") else {
        return Ok(readings::BookReadings {
            terms: vec![],
            corrections: vec![],
        });
    };
    if extension.get("schemaVersion").and_then(|v| v.as_u64()) != Some(1) {
        return Err(AppError::Other("不支持的书籍修订快照版本".into()));
    }
    let mut data: readings::BookReadings = serde_json::from_value(
        extension
            .get("bookReadings")
            .cloned()
            .ok_or_else(|| AppError::Other("书籍修订快照不完整".into()))?,
    )?;
    if data.terms.len() > 100_000 || data.corrections.len() > 100_000 {
        return Err(AppError::Other("书籍修订数量超过限制".into()));
    }
    let mut seen = BTreeSet::new();
    for term in &mut data.terms {
        term.term = term.term.trim().to_owned();
        if term.term.is_empty()
            || term.term.chars().count() > 200
            || term.gloss.chars().count() > 2000
            || term.note.as_ref().is_some_and(|n| n.chars().count() > 2000)
            || !seen.insert(term.term.clone())
        {
            return Err(AppError::Other("词表快照包含无效或重复词条".into()));
        }
        if language_changed {
            term.reading = None;
        } else if let Some(reading) = &mut term.reading {
            if primary(&draft.manifest.source_lang) == "ja" {
                *reading = readings::normalize_reading(reading)?;
            } else if reading.chars().count() > 200 {
                return Err(AppError::Other("词表读音过长".into()));
            }
        }
    }
    if language_changed {
        data.corrections.clear();
    }
    let sentences: HashMap<_, _> = draft
        .chapters
        .iter()
        .flat_map(|(_, c)| {
            c.blocks.iter().flat_map(|b| {
                b.sentences
                    .iter()
                    .map(|s| ((c.chapter_id.as_str(), s.id.as_str()), s))
            })
        })
        .collect();
    for correction in &mut data.corrections {
        let valid = sentences
            .get(&(
                correction.chapter_id.as_str(),
                correction.sentence_id.as_str(),
            ))
            .is_some_and(|s| {
                correction.s >= 0
                    && correction.e > correction.s
                    && s.text
                        .encode_utf16()
                        .collect::<Vec<_>>()
                        .get(correction.s as usize..correction.e as usize)
                        .and_then(|span| String::from_utf16(span).ok())
                        .as_deref()
                        == Some(correction.surface.as_str())
            });
        if !valid || correction.surface.chars().count() > 200 {
            return Err(AppError::Other("快照读音与原文位置不匹配".into()));
        }
        correction.reading = readings::normalize_reading(&correction.reading)?;
    }
    Ok(data)
}

pub(super) async fn insert_annotations(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
    data: readings::BookReadings,
) -> Result<()> {
    for term in data.terms {
        sqlx::query("INSERT OR IGNORE INTO book_terms(library_id,term,reading,gloss,note) VALUES (?,?,?,?,?)")
            .bind(id).bind(term.term).bind(term.reading).bind(term.gloss).bind(term.note).execute(&mut **tx).await?;
    }
    for correction in data.corrections {
        sqlx::query("INSERT OR IGNORE INTO reading_corrections(library_id,chapter_id,sentence_id,start_utf16,end_utf16,surface,reading) VALUES (?,?,?,?,?,?,?)")
            .bind(id).bind(correction.chapter_id).bind(correction.sentence_id).bind(correction.s).bind(correction.e).bind(correction.surface).bind(correction.reading).execute(&mut **tx).await?;
    }
    Ok(())
}
