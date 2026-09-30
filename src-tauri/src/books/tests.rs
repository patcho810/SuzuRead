use super::*;
use crate::db::{self, progress};
use srpkg_core::PackageBuilder;

async fn store() -> (PathBuf, BookStore) {
    let root = std::env::temp_dir().join(format!("suzuread-books-{}", uuid::Uuid::new_v4()));
    let pool = db::init_pool(&root.join("test.sqlite")).await.unwrap();
    (root.clone(), BookStore::new(&root, pool))
}
async fn cleanup(root: PathBuf, store: BookStore) {
    store.pool.close().await;
    drop(store);
    crate::test_support::remove_test_dir(&root).await;
}
fn options(lang: &str) -> ImportOptions {
    ImportOptions {
        title: "Same title".into(),
        authors: vec![],
        source_lang: lang.into(),
        target_lang: "zh-CN".into(),
        word_mode: WordMode::Auto,
    }
}
fn package() -> Vec<u8> {
    let mut draft = draft_text("book.txt", "日本語です。".as_bytes().to_vec()).unwrap();
    let s = &mut draft.chapters[0].1.blocks[0].sentences[0];
    s.translation = Some(
        serde_json::from_value(serde_json::json!({"text":"日语。","translator":"ai"})).unwrap(),
    );
    s.tokens.push(
        serde_json::from_value(
            serde_json::json!({"s":0,"e":3,"surface":"日本語","phonetic":"にほんご"}),
        )
        .unwrap(),
    );
    draft.manifest.features.tokenized = true;
    draft.manifest.features.fine_translation = true;
    let mut builder = PackageBuilder::new(&draft.manifest).unwrap();
    for (file, ch) in draft.chapters {
        builder.add_chapter(&file, &ch).unwrap();
    }
    builder.finish().unwrap()
}

#[tokio::test]
async fn import_preview_cancel_failure_duplicate_and_languages() {
    let (root, store) = store().await;
    let p = store
        .prepare("one.txt", b"Mr. Smith's book. Hello world!".to_vec())
        .await
        .unwrap();
    assert_eq!(p.sentence_count, 2);
    assert!(store.list().await.unwrap().is_empty());
    let mut invalid = options("en");
    invalid.title.clear();
    assert!(store.commit(&p.import_id, invalid).await.is_err());
    let en = store.commit(&p.import_id, options("en")).await.unwrap();
    assert_eq!(en.book.package.source_lang, "en");
    let manifest = store.manifest(&en.book.book_id).await.unwrap();
    let chapter = store
        .chapter(&en.book.book_id, &manifest.chapters[0].file)
        .await
        .unwrap();
    assert!(chapter.blocks[0].sentences[0].text.starts_with("Mr. Smith"));
    store
        .set_word_mode(&en.book.book_id, WordMode::Sentence)
        .await
        .unwrap();
    let p = store
        .prepare("renamed.txt", b"Mr. Smith's book. Hello world!".to_vec())
        .await
        .unwrap();
    let duplicate = store.commit(&p.import_id, options("ja")).await.unwrap();
    assert!(duplicate.already_existed);
    assert_eq!(duplicate.book.book_id, en.book.book_id);
    assert_eq!(duplicate.book.word_mode, WordMode::Sentence);
    assert_eq!(duplicate.book.package.source_lang, "en");
    let cancelled = store
        .prepare("two.txt", "違う本。".as_bytes().to_vec())
        .await
        .unwrap();
    store.cancel(&cancelled.import_id).await;
    assert!(store
        .commit(&cancelled.import_id, options("ja"))
        .await
        .is_err());
    let p = store
        .prepare("two.txt", "違う本。".as_bytes().to_vec())
        .await
        .unwrap();
    let ja = store.commit(&p.import_id, options("ja")).await.unwrap();
    assert_ne!(ja.book.book_id, en.book.book_id); // same titles never merge
    assert_eq!(store.list().await.unwrap().len(), 2);
    let reopened = BookStore::new(&root, store.pool.clone());
    assert_eq!(
        reopened
            .manifest(&ja.book.book_id)
            .await
            .unwrap()
            .source_lang,
        "ja"
    );
    drop(reopened);
    cleanup(root, store).await;
}

#[tokio::test]
async fn changed_package_language_keeps_ids_translation_but_drops_old_tokens() {
    let (root, store) = store().await;
    let original = draft_package(package()).unwrap();
    let original_id = original.chapters[0].1.blocks[0].sentences[0].id.clone();
    let p = store.prepare("test.srpkg", package()).await.unwrap();
    assert!(p.has_tokens && p.has_phonetics);
    assert_eq!(p.translated_count, 1);
    let imported = store.commit(&p.import_id, options("en")).await.unwrap();
    let m = store.manifest(&imported.book.book_id).await.unwrap();
    let chapter = store
        .chapter(&imported.book.book_id, &m.chapters[0].file)
        .await
        .unwrap();
    let s = &chapter.blocks[0].sentences[0];
    assert_eq!(s.id, original_id);
    assert!(s.tokens.is_empty());
    assert_eq!(s.translation.as_ref().unwrap().text, "日语。");
    let editor: EditorState = read_json(
        &store
            .project_dir(imported.book.project_id.as_deref().unwrap())
            .unwrap()
            .join("editor.json"),
    )
    .await
    .unwrap();
    assert!(!editor.sentences[&original_id].translated);
    assert!(editor.sentences[&original_id].translation_imported);
    assert!(!m.features.tokenized);
    cleanup(root, store).await;
}

#[tokio::test]
async fn legacy_package_mapping_preserves_progress_history_and_reading_data() {
    let (root, store) = store().await;
    let bytes = package();
    let draft = draft_package(bytes.clone()).unwrap();
    let ch = &draft.chapters[0].1;
    let id = uuid::Uuid::new_v4().to_string();
    let path = root.join("old.srpkg");
    tokio::fs::write(&path, &bytes).await.unwrap();
    packages::insert(
        &store.pool,
        &packages::NewPackage {
            library_id: id.clone(),
            manifest_package_id: None,
            file_path: path.to_string_lossy().into(),
            title: "Old".into(),
            authors: vec![],
            source_lang: "ja".into(),
            target_lang: "zh-CN".into(),
            checksum: srpkg_core::sha256_hex(&bytes),
        },
    )
    .await
    .unwrap();
    progress::save(
        &store.pool,
        &id,
        &ch.chapter_id,
        Some(&ch.blocks[0].id),
        0.4,
    )
    .await
    .unwrap();
    readings::save_term(
        &store.pool,
        &id,
        readings::BookTermInput {
            id: None,
            term: "日本語".into(),
            reading: Some("にほんご".into()),
            gloss: "日语".into(),
            note: None,
        },
    )
    .await
    .unwrap();
    readings::save_correction(
        &store.pool,
        &id,
        &readings::CorrectionInput {
            chapter_file: draft.chapters[0].0.clone(),
            chapter_id: ch.chapter_id.clone(),
            sentence_id: ch.blocks[0].sentences[0].id.clone(),
            s: 0,
            e: 3,
            surface: "日本語".into(),
            reading: "にほんご".into(),
        },
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO history(kind,text,lang,library_id,chapter_file,sentence_id) VALUES ('word','日本語','ja',?,?,?)").bind(&id).bind(&draft.chapters[0].0).bind(&ch.blocks[0].sentences[0].id).execute(&store.pool).await.unwrap();
    let mapped = store.ensure_project(&id).await.unwrap();
    assert_eq!(mapped.book_id, id);
    assert_eq!(
        store.ensure_project(&id).await.unwrap().project_id,
        mapped.project_id
    );
    assert_eq!(
        progress::get(&store.pool, &id)
            .await
            .unwrap()
            .unwrap()
            .scroll_ratio,
        0.4
    );
    let data = readings::get(&store.pool, &id).await.unwrap();
    assert_eq!((data.terms.len(), data.corrections.len()), (1, 1));
    assert_eq!(
        store
            .glossary(mapped.project_id.as_deref().unwrap())
            .await
            .unwrap()
            .unwrap()[0]
            .gloss,
        "日语"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM history WHERE library_id=?")
            .bind(&id)
            .fetch_one(&store.pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(tokio::fs::read(path).await.unwrap(), bytes);
    cleanup(root, store).await;
}

#[tokio::test]
async fn project_adoption_shared_content_glossary_and_delete_isolation() {
    let (root, store) = store().await;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = store.project_dir(&id).unwrap();
    let draft = draft_text("legacy.txt", b"Hello world.".to_vec()).unwrap();
    write_json(&dir.join("manifest.json"), &draft.manifest)
        .await
        .unwrap();
    write_json(&dir.join(&draft.chapters[0].0), &draft.chapters[0].1)
        .await
        .unwrap();
    let term = GlossaryEntry {
        id: "old-term".into(),
        term: "hello".into(),
        reading: None,
        gloss: "你好".into(),
        note: None,
    };
    write_json(
        &dir.join("editor.json"),
        &EditorState {
            glossary: vec![term.clone()],
            ..Default::default()
        },
    )
    .await
    .unwrap();
    projects::insert(
        &store.pool,
        &projects::NewProject {
            project_id: id.clone(),
            title: "Legacy".into(),
            authors: vec![],
            source_lang: "en".into(),
            target_lang: "zh-CN".into(),
            dir_path: dir.to_string_lossy().into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(store.list().await.unwrap()[0].book_id, id);
    assert_eq!(store.list().await.unwrap().len(), 1);
    let stable_id = readings::get(&store.pool, &id).await.unwrap().terms[0].id;
    let mut edited = term;
    edited.gloss = "您好".into();
    store.save_glossary(&id, &[edited]).await.unwrap();
    let data = readings::get(&store.pool, &id).await.unwrap();
    assert_eq!(data.terms[0].id, stable_id);
    assert_eq!(data.terms[0].gloss, "您好");
    let mut chapter = draft.chapters[0].1.clone();
    chapter.blocks[0].sentences[0].text = "Changed content.".into();
    write_json(&dir.join(&draft.chapters[0].0), &chapter)
        .await
        .unwrap();
    assert_eq!(
        store
            .chapter(&id, &draft.chapters[0].0)
            .await
            .unwrap()
            .blocks[0]
            .sentences[0]
            .text,
        "Changed content."
    );
    let p = store
        .prepare("other.txt", b"Other book".to_vec())
        .await
        .unwrap();
    let other = store
        .commit(&p.import_id, options("en"))
        .await
        .unwrap()
        .book;
    store.delete(&id).await.unwrap();
    assert!(store.record(&id).await.is_err());
    assert!(store.manifest(&other.book_id).await.is_ok());
    assert!(!dir.exists());
    cleanup(root, store).await;
}

#[tokio::test]
async fn file_failure_leaves_draft_retryable_without_book_rows() {
    let (root, store) = store().await;
    tokio::fs::write(root.join("projects"), b"block directory creation")
        .await
        .unwrap();
    let p = store.prepare("test.txt", b"Hello".to_vec()).await.unwrap();
    assert!(store.commit(&p.import_id, options("en")).await.is_err());
    assert!(store.list().await.unwrap().is_empty());
    tokio::fs::remove_file(root.join("projects")).await.unwrap();
    assert!(store.commit(&p.import_id, options("en")).await.is_ok());
    cleanup(root, store).await;
}

#[tokio::test]
async fn failed_delete_restores_content_and_index() {
    let (root, store) = store().await;
    let p = store.prepare("test.txt", b"Hello".to_vec()).await.unwrap();
    let book = store
        .commit(&p.import_id, options("en"))
        .await
        .unwrap()
        .book;
    sqlx::query("CREATE TRIGGER reject_delete BEFORE DELETE ON projects BEGIN SELECT RAISE(FAIL,'test delete failure'); END").execute(&store.pool).await.unwrap();
    assert!(store.delete(&book.book_id).await.is_err());
    assert!(store.manifest(&book.book_id).await.is_ok());
    assert_eq!(store.list().await.unwrap().len(), 1);
    cleanup(root, store).await;
}

#[test]
fn imported_paths_cannot_overwrite_sidecar_or_collide_on_windows() {
    let mut draft = draft_package(package()).unwrap();
    draft.chapters[0].0 = "editor.json".into();
    draft.manifest.chapters[0].file = "editor.json".into();
    draft.manifest.cover = Some("MANIFEST.JSON".into());
    draft.assets.insert("MANIFEST.JSON".into(), vec![1]);
    draft.assets.insert("con.png".into(), vec![2]);
    draft.assets.insert("CON.PNG".into(), vec![3]);
    let id = draft.chapters[0].1.chapter_id.clone();
    normalize_paths(&mut draft);
    assert_eq!(draft.chapters[0].0, "content/ch001.json");
    assert_eq!(draft.chapters[0].1.chapter_id, id);
    assert_eq!(draft.assets.len(), 3);
    assert!(draft.assets.keys().all(|p| p.starts_with("assets/image")));
    assert!(draft
        .assets
        .contains_key(draft.manifest.cover.as_ref().unwrap()));
}

#[tokio::test]
async fn snapshot_annotations_roundtrip_and_invalid_snapshot_is_atomic() {
    let (root, store) = store().await;
    let preview = store.prepare("book.srpkg", package()).await.unwrap();
    let book = store
        .commit(&preview.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    readings::save_term(
        &store.pool,
        &book.book_id,
        readings::BookTermInput {
            id: None,
            term: "日本語".into(),
            reading: Some("にほんご".into()),
            gloss: "日语".into(),
            note: None,
        },
    )
    .await
    .unwrap();
    let mut manifest = store.manifest(&book.book_id).await.unwrap();
    let chapter = store
        .chapter(&book.book_id, &manifest.chapters[0].file)
        .await
        .unwrap();
    readings::save_correction(
        &store.pool,
        &book.book_id,
        &readings::CorrectionInput {
            chapter_file: manifest.chapters[0].file.clone(),
            chapter_id: chapter.chapter_id.clone(),
            sentence_id: chapter.blocks[0].sentences[0].id.clone(),
            s: 0,
            e: 3,
            surface: "日本語".into(),
            reading: "にほんご".into(),
        },
    )
    .await
    .unwrap();
    store
        .snapshot_annotations(book.project_id.as_deref().unwrap(), &mut manifest)
        .await
        .unwrap();
    let mut builder = PackageBuilder::new(&manifest).unwrap();
    builder
        .add_chapter(&manifest.chapters[0].file, &chapter)
        .unwrap();
    let bytes = builder.finish().unwrap();
    let p = store.prepare("snapshot.srpkg", bytes).await.unwrap();
    let copy = store
        .commit(&p.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    let copied = readings::get(&store.pool, &copy.book_id).await.unwrap();
    assert_eq!(copied.terms[0].gloss, "日语");
    assert_eq!(copied.corrections[0].reading, "にほんご");
    assert_ne!(
        copied.terms[0].id,
        readings::get(&store.pool, &book.book_id)
            .await
            .unwrap()
            .terms[0]
            .id
    );
    manifest.extensions["suzuread"]["bookReadings"]["corrections"][0]["e"] = 1.into();
    let mut builder = PackageBuilder::new(&manifest).unwrap();
    builder
        .add_chapter(&manifest.chapters[0].file, &chapter)
        .unwrap();
    let p = store
        .prepare("invalid.srpkg", builder.finish().unwrap())
        .await
        .unwrap();
    assert!(store.commit(&p.import_id, options("ja")).await.is_err());
    assert_eq!(store.list().await.unwrap().len(), 2);
    cleanup(root, store).await;
}
