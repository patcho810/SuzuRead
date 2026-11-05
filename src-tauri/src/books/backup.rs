//! Per-book backups include private editing state; restores always create a new book.
use super::*;
use crate::db::{glossaries, progress};
use srpkg_core::PackageBuilder;

const PRIVATE_FILE: &str = "suzuread-backup.json";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupState {
    version: u32,
    editor: EditorState,
    readings: readings::BookReadings,
    progress: Option<progress::ReadingProgress>,
    glossaries: Vec<glossaries::GlossaryCollection>,
    word_mode: WordMode,
    workflows: Vec<(String, serde_json::Value)>,
}

impl BookStore {
    pub async fn backup(&self, book_id: &str) -> Result<Vec<u8>> {
        let book = self.ensure_project(book_id).await?;
        let _guard = self.operation.lock().await;
        let project_id = book.project_id.as_deref().unwrap();
        let dir = self.project_dir(project_id)?;
        let mut manifest: Manifest = read_json(&dir.join("manifest.json")).await?;
        manifest.spec_version = srpkg_core::manifest::SPEC_VERSION.to_owned();
        self.snapshot_annotations(project_id, &mut manifest).await?;
        let mut builder = PackageBuilder::new(&manifest)?;
        let mut assets = BTreeSet::new();
        if let Some(cover) = &manifest.cover {
            assets.insert(cover.clone());
        }
        for meta in &manifest.chapters {
            sanitize_entry_name(&meta.file)?;
            let chapter: Chapter = read_json(&dir.join(&meta.file)).await?;
            for block in &chapter.blocks {
                if let Some(image) = &block.image {
                    assets.insert(image.src.clone());
                }
            }
            builder.add_chapter(&meta.file, &chapter)?;
        }
        for asset in assets {
            sanitize_entry_name(&asset)?;
            builder.add_asset(&asset, &tokio::fs::read(dir.join(&asset)).await?)?;
        }
        let workspace = glossaries::workspace(&self.pool, book_id).await?;
        let mut collections: HashMap<_, _> = workspace
            .collections
            .into_iter()
            .map(|collection| (collection.id.clone(), collection))
            .collect();
        let editor = if tokio::fs::try_exists(dir.join("editor.json")).await? {
            read_json(&dir.join("editor.json")).await?
        } else {
            EditorState::default()
        };
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT chapter_file,payload FROM ai_workflows WHERE project_id=?")
                .bind(project_id)
                .fetch_all(&self.pool)
                .await?;
        let workflows = rows
            .into_iter()
            .map(|(file, json)| Ok((file, serde_json::from_str(&json)?)))
            .collect::<Result<Vec<_>>>()?;
        let private = BackupState {
            version: 1,
            editor,
            readings: readings::get(&self.pool, book_id).await?,
            progress: progress::get(&self.pool, book_id).await?,
            word_mode: book.word_mode,
            glossaries: workspace
                .linked_ids
                .iter()
                .filter_map(|id| collections.remove(id))
                .collect(),
            workflows,
        };
        builder.add_asset(PRIVATE_FILE, &serde_json::to_vec(&private)?)?;
        let bytes = builder.finish()?;
        if bytes.len() > 256 * 1024 * 1024 {
            return Err(AppError::Other("备份不能超过 256 MiB".into()));
        }
        // Backups may contain unconfirmed translations; only format validity is required.
        let mut reader = SafeZipReader::open(bytes.clone())?;
        validate::full_check(&mut reader)?;
        reader.read_entry(PRIVATE_FILE)?;
        Ok(bytes)
    }

    pub async fn restore_backup(&self, bytes: Vec<u8>) -> Result<BookRecord> {
        if bytes.len() > 256 * 1024 * 1024 {
            return Err(AppError::Other("备份不能超过 256 MiB".into()));
        }
        let mut reader = SafeZipReader::open(bytes.clone())?;
        let private: BackupState = serde_json::from_slice(
            &reader
                .read_entry(PRIVATE_FILE)?
                .ok_or_else(|| AppError::Other("这不是 SuzuRead 作品备份".into()))?,
        )?;
        if private.version != 1 {
            return Err(AppError::Other("不支持此备份版本".into()));
        }
        if private.glossaries.len() > 100 {
            return Err(AppError::Other("备份最多关联 100 个术语表".into()));
        }
        if let Some(position) = &private.progress {
            if !position.scroll_ratio.is_finite()
                || !(0.0..=1.0).contains(&position.scroll_ratio)
                || position.text_offset < 0
                || position.text_offset > i64::from(u32::MAX)
            {
                return Err(AppError::Other("备份中的阅读位置无效".into()));
            }
        }
        let mut workflow_files = BTreeSet::new();
        for (file, payload) in &private.workflows {
            sanitize_entry_name(file)?;
            if !workflow_files.insert(file)
                || !payload.is_object()
                || serde_json::to_vec(payload)?.len() > 8 * 1024 * 1024
            {
                return Err(AppError::Other("备份中的 AI 任务记录无效".into()));
            }
        }
        for collection in &private.glossaries {
            glossaries::validate(collection)?;
        }
        let mut draft = draft_package(bytes)?;
        let original_files: Vec<_> = draft
            .manifest
            .chapters
            .iter()
            .map(|meta| meta.file.clone())
            .collect();
        let options = ImportOptions {
            title: format!("{}（恢复）", draft.manifest.title),
            authors: draft.manifest.authors.clone(),
            source_lang: draft.manifest.source_lang.clone(),
            target_lang: draft.manifest.target_lang.clone(),
            word_mode: private.word_mode,
        };
        validate_options(&options)?;
        // A unique identity prevents deduplication from modifying the existing book.
        draft.checksum = format!("backup:{}", uuid::Uuid::new_v4());
        let id = uuid::Uuid::new_v4().to_string();
        {
            let _guard = self.operation.lock().await;
            self.materialize(&id, draft, options, true).await?;
        }
        let result = self
            .restore_private_state(&id, private, &original_files)
            .await;
        if let Err(error) = result {
            self.delete(&id).await.map_err(|cleanup| {
                AppError::Other(format!(
                    "恢复失败：{error}；清理未完成的新副本失败：{cleanup}"
                ))
            })?;
            return Err(error);
        }
        self.record(&id).await
    }

    async fn restore_private_state(
        &self,
        id: &str,
        mut private: BackupState,
        original_files: &[String],
    ) -> Result<()> {
        let book = self.record(id).await?;
        let project = book.project_id.as_deref().unwrap();
        let dir = self.project_dir(project)?;
        let manifest: Manifest = read_json(&dir.join("manifest.json")).await?;
        let aliases: HashMap<_, _> = original_files
            .iter()
            .zip(&manifest.chapters)
            .map(|(old, new)| (old.as_str(), new.file.as_str()))
            .collect();
        if let Some(position) = &mut private.editor.current_position {
            position.chapter_file = aliases
                .get(position.chapter_file.as_str())
                .ok_or_else(|| AppError::Other("备份中的编辑位置无效".into()))?
                .to_string();
        }
        for issue in &mut private.editor.last_validation {
            if let Some(file) = aliases.get(issue.chapter_file.as_str()) {
                issue.chapter_file = (*file).into();
            }
        }
        // Validate reading corrections against the restored source before inserting them.
        let mut restored_chapters = Vec::new();
        for meta in &manifest.chapters {
            restored_chapters.push((
                meta.file.clone(),
                read_json::<Chapter>(&dir.join(&meta.file)).await?,
            ));
        }
        let mut check_manifest = manifest.clone();
        if !check_manifest.extensions.is_object() {
            check_manifest.extensions = serde_json::json!({});
        }
        check_manifest.extensions["suzuread"] =
            serde_json::json!({"schemaVersion":1,"bookReadings":private.readings});
        let checked = snapshot::imported_annotations(
            &Draft {
                manifest: check_manifest,
                chapters: restored_chapters,
                assets: BTreeMap::new(),
                checksum: String::new(),
                format: "srpkg".into(),
                created: Instant::now(),
            },
            false,
        )?;
        write_json(&dir.join("editor.json"), &private.editor).await?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM book_terms WHERE library_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM reading_corrections WHERE library_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        snapshot::insert_annotations(&mut tx, id, checked).await?;
        for (priority, collection) in private.glossaries.into_iter().enumerate() {
            let collection_id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO glossary_collections(id,name,entries_json) VALUES (?,?,?)")
                .bind(&collection_id)
                .bind(format!("{}（恢复）", collection.name))
                .bind(serde_json::to_string(&collection.entries)?)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO book_glossaries(library_id,collection_id,priority) VALUES (?,?,?)",
            )
            .bind(id)
            .bind(collection_id)
            .bind(priority as i64)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(position) = private.progress {
            if manifest
                .chapters
                .iter()
                .any(|meta| meta.id == position.chapter_id)
            {
                sqlx::query(
                    "INSERT INTO reading_progress(library_id,chapter_id,block_id,scroll_ratio,sentence_id,text_offset,note_id,text_kind,updated_at) \
                     VALUES (?,?,?,?,?,?,?,?,datetime('now'))",
                )
                .bind(id)
                .bind(position.chapter_id)
                .bind(position.block_id)
                .bind(position.scroll_ratio)
                .bind(position.sentence_id)
                .bind(position.text_offset)
                .bind(position.note_id)
                .bind(position.text_kind)
                .execute(&mut *tx)
                .await?;
            }
        }
        for (file, payload) in private.workflows {
            if let Some(mapped) = aliases.get(file.as_str()) {
                sqlx::query(
                    "INSERT INTO ai_workflows(project_id,chapter_file,payload) VALUES (?,?,?)",
                )
                .bind(project)
                .bind(mapped)
                .bind(serde_json::to_string(&payload)?)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}
