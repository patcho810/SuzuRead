//! Reusable AI terminology. Collections outlive books and never enter srpkg exports.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::ai::prompt::GlossaryHint;
use crate::editor::GlossaryEntry;
use crate::error::{AppError, Result};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryCollection {
    pub id: String,
    pub name: String,
    pub entries: Vec<GlossaryEntry>,
    /// Optimistic concurrency: saving stale content must not overwrite another editor.
    pub revision: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryWorkspace {
    pub collections: Vec<GlossaryCollection>,
    /// First ID has highest priority when a term occurs in several collections.
    pub linked_ids: Vec<String>,
}

pub(crate) fn validate(collection: &GlossaryCollection) -> Result<()> {
    if collection.name.trim().is_empty() || collection.name.chars().count() > 120 {
        return Err(AppError::Other("术语表名称需要 1 至 120 个字符".into()));
    }
    if collection.entries.len() > 10_000 {
        return Err(AppError::Other("单个术语表最多包含一万条词条".into()));
    }
    let mut ids = HashSet::new();
    let mut terms = HashSet::new();
    for entry in &collection.entries {
        if entry.id.trim().is_empty()
            || !ids.insert(&entry.id)
            || entry.term.trim().is_empty()
            || !terms.insert(entry.term.trim())
            || entry.term.chars().count() > 200
            || entry.gloss.chars().count() > 2000
            || entry
                .reading
                .as_ref()
                .is_some_and(|text| text.chars().count() > 200)
            || entry
                .note
                .as_ref()
                .is_some_and(|text| text.chars().count() > 2000)
        {
            return Err(AppError::Other(
                "术语原文不能为空或重复；原文/读音最多 200 字，译名/备注最多 2000 字".into(),
            ));
        }
    }
    Ok(())
}

pub async fn workspace(pool: &SqlitePool, library_id: &str) -> Result<GlossaryWorkspace> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT id, name, entries_json, revision FROM glossary_collections ORDER BY name, id",
    )
    .fetch_all(pool)
    .await?;
    let collections = rows
        .into_iter()
        .map(|(id, name, entries, revision)| {
            Ok(GlossaryCollection {
                id,
                name,
                entries: serde_json::from_str(&entries)?,
                revision,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let linked_ids = sqlx::query_scalar(
        "SELECT collection_id FROM book_glossaries WHERE library_id=? ORDER BY priority, collection_id",
    ).bind(library_id).fetch_all(pool).await?;
    Ok(GlossaryWorkspace {
        collections,
        linked_ids,
    })
}

/// Terms of the collections linked to a book, highest priority first, as AI hints. A term that
/// occurs in several collections keeps the entry of the highest-priority one.
pub async fn linked_hints(pool: &SqlitePool, library_id: &str) -> Result<Vec<GlossaryHint>> {
    let collections: Vec<String> = sqlx::query_scalar(
        "SELECT c.entries_json FROM book_glossaries b          JOIN glossary_collections c ON c.id = b.collection_id          WHERE b.library_id = ? ORDER BY b.priority, b.collection_id",
    )
    .bind(library_id)
    .fetch_all(pool)
    .await?;
    let mut seen = HashSet::new();
    let mut hints = Vec::new();
    for entries in collections {
        for entry in serde_json::from_str::<Vec<GlossaryEntry>>(&entries)? {
            let term = entry.term.trim().to_owned();
            if term.is_empty() || !seen.insert(term.to_lowercase()) {
                continue;
            }
            let gloss = match entry.gloss.trim() {
                "" => entry.note.clone().unwrap_or_default(),
                gloss => gloss.to_owned(),
            };
            hints.push(GlossaryHint {
                term,
                reading: entry.reading,
                gloss,
                note: entry.note,
            });
        }
    }
    Ok(hints)
}

/// Called once when adopting an old project or importing an old package, including
/// books first opened after the schema migration has already run.
pub(crate) async fn adopt_legacy_terms(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO glossary_collections(id,name,entries_json)
         SELECT 'legacy:' || p.library_id, p.title || ' · 原术语表',
           json_group_array(json_object('id','legacy:' || t.id,'term',t.term,
             'reading',t.reading,'gloss',t.gloss,'note',t.note))
         FROM packages p JOIN book_terms t ON t.library_id=p.library_id
         WHERE p.library_id=? GROUP BY p.library_id",
    )
    .bind(library_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT OR IGNORE INTO book_glossaries(library_id,collection_id,priority)
         SELECT ?,id,0 FROM glossary_collections WHERE id='legacy:' || ?",
    )
    .bind(library_id)
    .bind(library_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn save(
    pool: &SqlitePool,
    mut collection: GlossaryCollection,
) -> Result<GlossaryCollection> {
    validate(&collection)?;
    collection.name = collection.name.trim().into();
    for entry in &mut collection.entries {
        entry.term = entry.term.trim().into();
    }
    let entries = serde_json::to_string(&collection.entries)?;
    if collection.id.is_empty() {
        collection.id = uuid::Uuid::new_v4().to_string();
        collection.revision = 1;
        sqlx::query("INSERT INTO glossary_collections(id, name, entries_json) VALUES (?, ?, ?)")
            .bind(&collection.id)
            .bind(&collection.name)
            .bind(entries)
            .execute(pool)
            .await?;
    } else {
        let updated = sqlx::query("UPDATE glossary_collections SET name=?, entries_json=?, revision=revision+1 WHERE id=? AND revision=?")
            .bind(&collection.name).bind(entries).bind(&collection.id).bind(collection.revision).execute(pool).await?;
        if updated.rows_affected() != 1 {
            return Err(AppError::Other(
                "术语表已被其他页面修改或删除，请重新载入后再保存".into(),
            ));
        }
        collection.revision += 1;
    }
    Ok(collection)
}

pub async fn link(pool: &SqlitePool, library_id: &str, collection_ids: &[String]) -> Result<()> {
    if collection_ids.len() > 100
        || collection_ids.iter().collect::<HashSet<_>>().len() != collection_ids.len()
    {
        return Err(AppError::Other(
            "关联术语表不能重复，最多关联 100 个".into(),
        ));
    }
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM book_glossaries WHERE library_id=?")
        .bind(library_id)
        .execute(&mut *transaction)
        .await?;
    for (priority, id) in collection_ids.iter().enumerate() {
        sqlx::query(
            "INSERT INTO book_glossaries(library_id, collection_id, priority) VALUES (?, ?, ?)",
        )
        .bind(library_id)
        .bind(id)
        .bind(priority as i64)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: &str, revision: i64) -> Result<()> {
    let deleted = sqlx::query("DELETE FROM glossary_collections WHERE id=? AND revision=?")
        .bind(id)
        .bind(revision)
        .execute(pool)
        .await?;
    if deleted.rows_affected() != 1 {
        return Err(AppError::Other("术语表已被修改，请重新载入后再删除".into()));
    }
    Ok(())
}
