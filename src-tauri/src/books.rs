//! Unified book identities. Existing library IDs remain valid; editable projects own content.
mod backup;
mod snapshot;
pub mod text_export;
use crate::{
    db::{
        packages::{self, PackageRecord},
        projects, readings,
    },
    editor::{EditorState, GlossaryEntry},
    error::{AppError, Result},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use srpkg_core::{
    ingest::{self, txt, Metadata},
    manifest::{Chapter, Manifest},
    reader::sanitize_entry_name,
    validate, SafeZipReader,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WordMode {
    #[default]
    Auto,
    Sentence,
}
impl WordMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Sentence => "sentence",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookRecord {
    #[serde(flatten)]
    pub package: PackageRecord,
    pub book_id: String,
    pub project_id: Option<String>,
    pub word_mode: WordMode,
    pub source_format: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub import_id: String,
    pub file_name: String,
    pub format: String,
    pub title: String,
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub chapter_count: usize,
    pub sentence_count: usize,
    pub translated_count: usize,
    pub has_tokens: bool,
    pub has_phonetics: bool,
    pub excerpt: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    pub title: String,
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub word_mode: WordMode,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedBook {
    pub book: BookRecord,
    pub already_existed: bool,
}

struct Draft {
    manifest: Manifest,
    chapters: Vec<(String, Chapter)>,
    assets: BTreeMap<String, Vec<u8>>,
    checksum: String,
    format: String,
    created: Instant,
}
pub struct BookStore {
    root: PathBuf,
    pool: SqlitePool,
    operation: Mutex<()>,
    pending: Mutex<HashMap<String, Draft>>,
}
impl BookStore {
    pub fn new(root: &Path, pool: SqlitePool) -> Self {
        Self {
            root: root.into(),
            pool,
            operation: Mutex::new(()),
            pending: Mutex::new(HashMap::new()),
        }
    }
    pub fn project_dir(&self, id: &str) -> Result<PathBuf> {
        uuid::Uuid::parse_str(id).map_err(|_| AppError::Other("无效的书籍工程标识".into()))?;
        Ok(self.root.join("projects").join(id))
    }
    pub async fn project_book_id(&self, id: &str) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT book_id FROM books WHERE project_id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?,
        )
    }
    pub async fn record(&self, id: &str) -> Result<BookRecord> {
        let package = packages::get(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::Other("书籍不存在".into()))?;
        let row: (Option<String>, String, String) = sqlx::query_as(
            "SELECT project_id, word_mode, source_format FROM books WHERE book_id = ?",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(BookRecord {
            book_id: id.into(),
            package,
            project_id: row.0,
            word_mode: if row.1 == "sentence" {
                WordMode::Sentence
            } else {
                WordMode::Auto
            },
            source_format: row.2,
        })
    }
    /// Idempotent metadata migration. Old project files stay exactly where they were.
    pub async fn list(&self) -> Result<Vec<BookRecord>> {
        let _guard = self.operation.lock().await;
        sqlx::query("INSERT OR IGNORE INTO books(book_id) SELECT library_id FROM packages")
            .execute(&self.pool)
            .await?;
        for project in projects::list(&self.pool).await? {
            if self.project_book_id(&project.project_id).await?.is_some() {
                continue;
            }
            self.project_dir(&project.project_id)?;
            let editor: EditorState =
                read_optional(&self.project_dir(&project.project_id)?.join("editor.json")).await?;
            let mut tx = self.pool.begin().await?;
            // Synthetic checksum denotes a project identity, never merges two equal titles/content.
            sqlx::query("INSERT INTO packages(library_id,file_path,title,authors_json,source_lang,target_lang,checksum) VALUES (?, '', ?, ?, ?, ?, ?)")
                .bind(&project.project_id).bind(&project.title).bind(serde_json::to_string(&project.authors)?)
                .bind(&project.source_lang).bind(&project.target_lang).bind(format!("project:{}", project.project_id)).execute(&mut *tx).await?;
            sqlx::query(
                "INSERT INTO books(book_id,project_id,source_format) VALUES (?, ?, 'project')",
            )
            .bind(&project.project_id)
            .bind(&project.project_id)
            .execute(&mut *tx)
            .await?;
            for term in &editor.glossary {
                if term.term.trim().is_empty() {
                    continue;
                }
                sqlx::query("INSERT OR IGNORE INTO book_terms(library_id,term,reading,gloss,note) VALUES (?, ?, ?, ?, ?)")
                    .bind(&project.project_id).bind(term.term.trim()).bind(&term.reading).bind(&term.gloss).bind(&term.note).execute(&mut *tx).await?;
            }
            crate::db::glossaries::adopt_legacy_terms(&mut tx, &project.project_id).await?;
            tx.commit().await?;
        }
        let mut records = Vec::new();
        for p in packages::list(&self.pool).await? {
            records.push(self.record(&p.library_id).await?);
        }
        Ok(records)
    }

    pub async fn ensure_project(&self, id: &str) -> Result<BookRecord> {
        let _guard = self.operation.lock().await;
        sqlx::query("INSERT OR IGNORE INTO books(book_id) SELECT library_id FROM packages WHERE library_id = ?").bind(id).execute(&self.pool).await?;
        let book = self.record(id).await?;
        if book.project_id.is_some() {
            return Ok(book);
        }
        let path = packages::file_path(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::Other("书籍不存在".into()))?;
        let bytes = tokio::fs::read(path).await?;
        let draft = draft_package(bytes)?;
        let options = ImportOptions {
            title: draft.manifest.title.clone(),
            authors: draft.manifest.authors.clone(),
            source_lang: draft.manifest.source_lang.clone(),
            target_lang: draft.manifest.target_lang.clone(),
            word_mode: book.word_mode,
        };
        self.materialize(id, draft, options, false).await?;
        self.record(id).await
    }
    pub async fn manifest(&self, id: &str) -> Result<Manifest> {
        let book = self.ensure_project(id).await?;
        read_json(
            &self
                .project_dir(book.project_id.as_deref().unwrap())?
                .join("manifest.json"),
        )
        .await
    }
    pub async fn chapter(&self, id: &str, file: &str) -> Result<Chapter> {
        let book = self.ensure_project(id).await?;
        let dir = self.project_dir(book.project_id.as_deref().unwrap())?;
        let manifest: Manifest = read_json(&dir.join("manifest.json")).await?;
        sanitize_entry_name(file)?;
        if !manifest.chapters.iter().any(|c| c.file == file) {
            return Err(AppError::Other("章节不属于本书".into()));
        }
        read_json(&dir.join(file)).await
    }
    pub async fn asset(&self, id: &str, entry: &str) -> Result<Vec<u8>> {
        sanitize_entry_name(entry)?;
        let book = self.ensure_project(id).await?;
        let dir = self.project_dir(book.project_id.as_deref().unwrap())?;
        let manifest: Manifest = read_json(&dir.join("manifest.json")).await?;
        let mut allowed = BTreeSet::new();
        if let Some(cover) = manifest.cover {
            allowed.insert(cover);
        }
        for meta in manifest.chapters {
            sanitize_entry_name(&meta.file)?;
            let chapter: Chapter = read_json(&dir.join(meta.file)).await?;
            for b in chapter.blocks {
                if let Some(image) = b.image {
                    allowed.insert(image.src);
                }
            }
        }
        if !allowed.contains(entry) {
            return Err(AppError::Other("不是本书图片资源".into()));
        }
        tokio::fs::read(dir.join(entry)).await.map_err(Into::into)
    }
    pub async fn set_word_mode(&self, id: &str, mode: WordMode) -> Result<()> {
        self.record(id).await?;
        sqlx::query("UPDATE books SET word_mode = ? WHERE book_id = ?")
            .bind(mode.as_str())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn prepare(&self, filename: &str, bytes: Vec<u8>) -> Result<ImportPreview> {
        let mut pending = self.pending.lock().await;
        pending.retain(|_, d| d.created.elapsed() < Duration::from_secs(3600));
        if pending.len() >= 3 {
            return Err(AppError::Other("请先关闭已有导入窗口".into()));
        }
        let format = filename
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let draft = match format.as_str() {
            "srpkg" => draft_package(bytes)?,
            "txt" => draft_text(filename, bytes)?,
            _ => return Err(AppError::Other("当前支持 TXT 和 .srpkg".into())),
        };
        let sentences: Vec<_> = draft
            .chapters
            .iter()
            .flat_map(|(_, c)| &c.blocks)
            .flat_map(|b| &b.sentences)
            .collect();
        let id = uuid::Uuid::new_v4().to_string();
        let preview = ImportPreview {
            import_id: id.clone(),
            file_name: filename.into(),
            format,
            title: draft.manifest.title.clone(),
            authors: draft.manifest.authors.clone(),
            source_lang: draft.manifest.source_lang.clone(),
            target_lang: draft.manifest.target_lang.clone(),
            chapter_count: draft.chapters.len(),
            sentence_count: sentences.len(),
            translated_count: sentences
                .iter()
                .filter(|s| {
                    s.translation
                        .as_ref()
                        .is_some_and(|t| !t.text.trim().is_empty())
                })
                .count(),
            has_tokens: sentences.iter().any(|s| !s.tokens.is_empty()),
            has_phonetics: sentences
                .iter()
                .any(|s| s.tokens.iter().any(|t| t.phonetic.is_some())),
            excerpt: sentences
                .iter()
                .take(5)
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
                .chars()
                .take(600)
                .collect(),
        };
        pending.insert(id, draft);
        Ok(preview)
    }
    pub async fn cancel(&self, id: &str) {
        self.pending.lock().await.remove(id);
    }
    pub async fn commit(&self, id: &str, options: ImportOptions) -> Result<ImportedBook> {
        validate_options(&options)?;
        let _guard = self.operation.lock().await;
        let mut pending = self.pending.lock().await;
        let draft = pending
            .get(id)
            .filter(|d| d.created.elapsed() < Duration::from_secs(3600))
            .ok_or_else(|| AppError::Other("导入预览已失效，请重新选择文件".into()))?;
        if draft.format == "txt" && !matches!(primary(&options.source_lang).as_str(), "ja" | "en") {
            return Err(AppError::Other("TXT 当前支持日语或英语".into()));
        }
        if let Some(existing) = packages::find_by_checksum(&self.pool, &draft.checksum).await? {
            sqlx::query("INSERT OR IGNORE INTO books(book_id) VALUES (?)")
                .bind(&existing.library_id)
                .execute(&self.pool)
                .await?;
            let book = self.record(&existing.library_id).await?;
            pending.remove(id);
            return Ok(ImportedBook {
                book,
                already_existed: true,
            });
        }
        // Keep the preview on every failure. Only consume it after files and DB commit.
        let book_id = uuid::Uuid::new_v4().to_string();
        self.materialize(&book_id, draft.clone_data(), options, true)
            .await?;
        pending.remove(id);
        Ok(ImportedBook {
            book: self.record(&book_id).await?,
            already_existed: false,
        })
    }
    async fn materialize(
        &self,
        book_id: &str,
        mut draft: Draft,
        options: ImportOptions,
        new: bool,
    ) -> Result<()> {
        let chapter_aliases = normalize_paths(&mut draft);
        let project_id = uuid::Uuid::new_v4().to_string();
        let dir = self.project_dir(&project_id)?;
        let language_changed =
            primary(&draft.manifest.source_lang) != primary(&options.source_lang);
        let annotations = snapshot::imported_annotations(&draft, language_changed)?;
        draft.manifest.title = options.title.trim().into();
        draft.manifest.authors = options.authors;
        draft.manifest.source_lang = options.source_lang;
        draft.manifest.target_lang = options.target_lang;
        if language_changed {
            draft.manifest.features.tokenized = false;
            draft.manifest.features.phonetic = false;
            for (_, chapter) in &mut draft.chapters {
                for block in &mut chapter.blocks {
                    for sentence in &mut block.sentences {
                        sentence.tokens.clear();
                    }
                }
            }
        }
        let result = async {
            tokio::fs::create_dir_all(&dir).await?;
            write_json(&dir.join("manifest.json"), &draft.manifest).await?;
            for (file, chapter) in &draft.chapters { sanitize_entry_name(file)?; write_json(&dir.join(file), chapter).await?; }
            for (file, bytes) in &draft.assets { sanitize_entry_name(file)?; let path = dir.join(file); if let Some(parent) = path.parent() { tokio::fs::create_dir_all(parent).await?; } tokio::fs::write(path, bytes).await?; }
            // Existing package translations are references, never automatically confirmed.
            let mut editor = EditorState::default();
            for sentence in draft.chapters.iter().flat_map(|(_, c)| &c.blocks).flat_map(|b| &b.sentences) {
                if sentence.translation.is_some() {
                    editor.sentences.insert(sentence.id.clone(), crate::editor::SentenceEditState {
                        translation_imported: true, ..Default::default()
                    });
                }
            }
            write_json(&dir.join("editor.json"), &editor).await?;
            let mut tx = self.pool.begin().await?;
            if new {
                sqlx::query("INSERT INTO packages(library_id,file_path,title,authors_json,source_lang,target_lang,checksum,manifest_package_id) VALUES (?, '', ?, ?, ?, ?, ?, ?)")
                    .bind(book_id).bind(&draft.manifest.title).bind(serde_json::to_string(&draft.manifest.authors)?)
                    .bind(&draft.manifest.source_lang).bind(&draft.manifest.target_lang).bind(&draft.checksum).bind(&draft.manifest.manifest_package_id).execute(&mut *tx).await?;
            }
            sqlx::query("INSERT INTO projects(project_id,title,authors_json,source_lang,target_lang,dir_path) VALUES (?, ?, ?, ?, ?, ?)")
                .bind(&project_id).bind(&draft.manifest.title).bind(serde_json::to_string(&draft.manifest.authors)?)
                .bind(&draft.manifest.source_lang).bind(&draft.manifest.target_lang).bind(dir.to_string_lossy().as_ref()).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO books(book_id,project_id,source_format,word_mode) VALUES (?, ?, ?, ?) ON CONFLICT(book_id) DO UPDATE SET project_id=excluded.project_id")
                .bind(book_id).bind(&project_id).bind(&draft.format).bind(options.word_mode.as_str()).execute(&mut *tx).await?;
            let locations: Vec<(i64,String)> = sqlx::query_as("SELECT id,chapter_file FROM history WHERE library_id=? AND chapter_file IS NOT NULL")
                .bind(book_id).fetch_all(&mut *tx).await?;
            let aliases:HashMap<_,_>=chapter_aliases.into_iter().collect();
            for (history_id, old_file) in locations {
                if let Some(file)=aliases.get(&old_file) {
                    sqlx::query("UPDATE history SET chapter_file=? WHERE id=?")
                        .bind(file).bind(history_id).execute(&mut *tx).await?;
                }
            }
            snapshot::insert_annotations(&mut tx, book_id, annotations).await?;
            crate::db::glossaries::adopt_legacy_terms(&mut tx, book_id).await?;
            tx.commit().await?;
            Ok::<_, AppError>(())
        }.await;
        if result.is_err() {
            let _ = tokio::fs::remove_dir_all(&dir).await;
        }
        result
    }
    pub async fn glossary(&self, project_id: &str) -> Result<Option<Vec<GlossaryEntry>>> {
        let Some(book_id) = self.project_book_id(project_id).await? else {
            return Ok(None);
        };
        let data = readings::get(&self.pool, &book_id).await?;
        Ok(Some(
            data.terms
                .into_iter()
                .map(|t| GlossaryEntry {
                    id: t.id.to_string(),
                    term: t.term,
                    reading: t.reading,
                    gloss: t.gloss,
                    note: t.note,
                })
                .collect(),
        ))
    }
    pub async fn save_glossary(&self, project_id: &str, entries: &[GlossaryEntry]) -> Result<()> {
        let Some(id) = self.project_book_id(project_id).await? else {
            return Ok(());
        };
        let _guard = self.operation.lock().await;
        let language = self.record(&id).await?.package.source_lang;
        let mut seen = BTreeSet::new();
        let mut normalized = Vec::new();
        for entry in entries {
            let term = entry.term.trim();
            if term.is_empty()
                || term.chars().count() > 200
                || entry.gloss.chars().count() > 2000
                || entry
                    .note
                    .as_ref()
                    .is_some_and(|n| n.chars().count() > 2000)
                || !seen.insert(term.to_owned())
            {
                return Err(AppError::Other(
                    "词表有空白、重复或过长词条，请先修正".into(),
                ));
            }
            let reading = entry
                .reading
                .as_deref()
                .filter(|r| !r.trim().is_empty())
                .map(|r| {
                    if primary(&language) == "ja" {
                        readings::normalize_reading(r)
                    } else if r.chars().count() <= 200 {
                        Ok(r.trim().to_owned())
                    } else {
                        Err(AppError::Other("读音过长".into()))
                    }
                })
                .transpose()?;
            normalized.push((entry, reading));
        }
        let mut tx = self.pool.begin().await?;
        let old: Vec<(i64, String)> =
            sqlx::query_as("SELECT id,term FROM book_terms WHERE library_id=?")
                .bind(&id)
                .fetch_all(&mut *tx)
                .await?;
        for (entry, reading) in normalized {
            sqlx::query("INSERT INTO book_terms(library_id,term,reading,gloss,note) VALUES (?,?,?,?,?) ON CONFLICT(library_id,term) DO UPDATE SET reading=excluded.reading,gloss=excluded.gloss,note=excluded.note")
                .bind(&id).bind(entry.term.trim()).bind(reading).bind(&entry.gloss).bind(&entry.note).execute(&mut *tx).await?;
        }
        for (term_id, term) in old {
            if !seen.contains(&term) {
                sqlx::query("DELETE FROM book_terms WHERE library_id=? AND id=?")
                    .bind(&id)
                    .bind(term_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
    pub async fn delete(&self, id: &str) -> Result<()> {
        let _guard = self.operation.lock().await;
        let book = self.record(id).await?;
        let path = packages::file_path(&self.pool, id).await?;
        let staged = if let Some(project_id) = &book.project_id {
            let dir = self.project_dir(project_id)?;
            if tokio::fs::try_exists(&dir).await? {
                let root = tokio::fs::canonicalize(self.root.join("projects")).await?;
                let resolved = tokio::fs::canonicalize(&dir).await?;
                if resolved == root || !resolved.starts_with(&root) {
                    return Err(AppError::Other("拒绝删除书籍目录外的文件".into()));
                }
                let trash =
                    dir.with_file_name(format!(".removed-{project_id}-{}", uuid::Uuid::new_v4()));
                tokio::fs::rename(&dir, &trash).await?;
                Some((dir, trash))
            } else {
                None
            }
        } else {
            None
        };
        let result = async {
            let mut tx = self.pool.begin().await?;
            sqlx::query("DELETE FROM packages WHERE library_id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            if let Some(project_id) = &book.project_id {
                sqlx::query("DELETE FROM projects WHERE project_id = ?")
                    .bind(project_id)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
            Ok::<_, AppError>(())
        }
        .await;
        if let Err(error) = result {
            if let Some((dir, trash)) = &staged {
                tokio::fs::rename(trash, dir).await?;
            }
            return Err(error);
        }
        // The deletion is committed. A locked leftover in the managed trash can be
        // cleaned later; it must not turn a successful deletion into a false failure.
        if let Some((_, trash)) = staged {
            let _ = remove_inside(&self.root.join("projects"), &trash).await;
        }
        if let Some(path) = path.filter(|p| !p.is_empty()) {
            let file = PathBuf::from(path);
            let root = self.root.join("packages");
            if file.starts_with(root) {
                let _ = tokio::fs::remove_file(file).await;
            }
        }
        Ok(())
    }
}
impl Draft {
    fn clone_data(&self) -> Self {
        Self {
            manifest: self.manifest.clone(),
            chapters: self.chapters.clone(),
            assets: self.assets.clone(),
            checksum: self.checksum.clone(),
            format: self.format.clone(),
            created: self.created,
        }
    }
}
pub fn primary(lang: &str) -> String {
    lang.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}
fn validate_options(o: &ImportOptions) -> Result<()> {
    if o.title.trim().is_empty()
        || o.title.chars().count() > 500
        || o.authors.len() > 50
        || o.authors.iter().any(|a| a.chars().count() > 200)
    {
        return Err(AppError::Other("请填写书名，并控制作者与标题长度".into()));
    }
    for lang in [&o.source_lang, &o.target_lang] {
        if lang.is_empty()
            || lang.len() > 35
            || !lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(AppError::Other("语言标识无效".into()));
        }
    }
    Ok(())
}
fn draft_text(filename: &str, bytes: Vec<u8>) -> Result<Draft> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(AppError::Other("TXT 不能超过 32 MiB".into()));
    }
    let checksum = srpkg_core::sha256_hex(&bytes);
    let text = String::from_utf8(bytes)
        .map_err(|_| AppError::Other("请先将 TXT 转换为 UTF-8 编码".into()))?;
    let raw = txt::parse(&text, &txt::TxtOptions::default())?;
    if raw.is_empty() {
        return Err(AppError::Other("TXT 没有可读内容".into()));
    }
    let meta = Metadata {
        title: Path::new(filename)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        authors: vec![],
        source_lang: "ja".into(),
        target_lang: "zh-CN".into(),
        package_id: format!("txt:{checksum}"),
    };
    let converted = ingest::assemble(&meta, raw);
    Ok(Draft {
        manifest: converted.manifest,
        chapters: converted.chapters,
        assets: BTreeMap::new(),
        checksum,
        format: "txt".into(),
        created: Instant::now(),
    })
}
fn draft_package(bytes: Vec<u8>) -> Result<Draft> {
    if bytes.len() > 256 * 1024 * 1024 {
        return Err(AppError::Other("阅读包不能超过 256 MiB".into()));
    }
    let checksum = srpkg_core::sha256_hex(&bytes);
    let mut reader = SafeZipReader::open(bytes)?;
    validate::full_check(&mut reader)?;
    let manifest = reader.manifest().clone();
    let mut chapters = Vec::new();
    let mut names = BTreeSet::new();
    if let Some(cover) = &manifest.cover {
        names.insert(cover.clone());
    }
    for meta in &manifest.chapters {
        let chapter: Chapter = serde_json::from_slice(&reader.read_chapter_raw(&meta.file)?)?;
        for block in &chapter.blocks {
            if let Some(image) = &block.image {
                names.insert(image.src.clone());
            }
        }
        chapters.push((meta.file.clone(), chapter));
    }
    let mut assets = BTreeMap::new();
    for name in names {
        let bytes = reader
            .read_entry(&name)?
            .ok_or_else(|| AppError::Other("书包缺少图片资源".into()))?;
        assets.insert(name, bytes);
    }
    Ok(Draft {
        manifest,
        chapters,
        assets,
        checksum,
        format: "srpkg".into(),
        created: Instant::now(),
    })
}
/// Imported names never become writable project paths. This also avoids Windows case
/// aliases and reserved device names, and prevents overwriting editor/manifest files.
fn normalize_paths(draft: &mut Draft) -> Vec<(String, String)> {
    let mut aliases = Vec::new();
    for (index, ((file, _), meta)) in draft
        .chapters
        .iter_mut()
        .zip(&mut draft.manifest.chapters)
        .enumerate()
    {
        let generated = format!("content/ch{:03}.json", index + 1);
        aliases.push((file.clone(), generated.clone()));
        *file = generated.clone();
        meta.file = generated;
    }
    let mut assets = BTreeMap::new();
    let mut names = HashMap::new();
    for (index, (name, data)) in std::mem::take(&mut draft.assets).into_iter().enumerate() {
        let ext = Path::new(&name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let ext = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "svg" | "bmp" => ext.as_str(),
            _ => "bin",
        };
        let generated = format!("assets/image{index:04}.{ext}");
        names.insert(name, generated.clone());
        assets.insert(generated, data);
    }
    if let Some(cover) = &mut draft.manifest.cover {
        if let Some(name) = names.get(cover) {
            *cover = name.clone();
        }
    }
    for (_, chapter) in &mut draft.chapters {
        for block in &mut chapter.blocks {
            if let Some(image) = &mut block.image {
                if let Some(name) = names.get(&image.src) {
                    image.src = name.clone();
                }
            }
        }
    }
    draft.assets = assets;
    aliases
}
pub async fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&tokio::fs::read(path).await?)?)
}
async fn read_optional<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}
async fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(path, serde_json::to_vec_pretty(value)?).await?;
    Ok(())
}
async fn remove_inside(root: &Path, dir: &Path) -> Result<()> {
    if !tokio::fs::try_exists(dir).await? {
        return Ok(());
    }
    let root = tokio::fs::canonicalize(root).await?;
    let dir = tokio::fs::canonicalize(dir).await?;
    if dir == root || !dir.starts_with(root) {
        return Err(AppError::Other("拒绝删除书籍目录外的文件".into()));
    }
    tokio::fs::remove_dir_all(dir).await?;
    Ok(())
}
