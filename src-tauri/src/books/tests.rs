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
    // Imported translations need no editor state: the sidecar starts empty.
    assert!(editor.sentences.is_empty());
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
    // Legacy libraries stored the package file itself; write that row shape directly.
    sqlx::query(
        "INSERT INTO packages(library_id,file_path,title,authors_json,source_lang,target_lang,checksum) \
         VALUES (?, ?, 'Old', '[]', 'ja', 'zh-CN', ?)",
    )
    .bind(&id)
    .bind(path.to_string_lossy().as_ref())
    .bind(srpkg_core::sha256_hex(&bytes))
    .execute(&store.pool)
    .await
    .unwrap();
    progress::save(
        &store.pool,
        &id,
        &ch.chapter_id,
        Some(&ch.blocks[0].id),
        0.4,
        None,
    )
    .await
    .unwrap();
    seed_term(&store.pool, &id).await;
    seed_correction(
        &store.pool,
        &id,
        &ch.chapter_id,
        &ch.blocks[0].sentences[0].id,
    )
    .await;
    sqlx::query("INSERT INTO history(kind,text,lang,library_id,chapter_file,sentence_id) VALUES ('word','日本語','ja',?,?,?)").bind(&id).bind(&draft.chapters[0].0).bind(&ch.blocks[0].sentences[0].id).execute(&store.pool).await.unwrap();
    store.migrate_legacy().await.unwrap();
    let mapped = store.open(&id).await.unwrap();
    assert_eq!(mapped.book_id, id);
    // Running the startup migration again must not re-unpack the book.
    store.migrate_legacy().await.unwrap();
    assert_eq!(store.open(&id).await.unwrap().project_id, mapped.project_id);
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
    let term = crate::editor::GlossaryEntry {
        id: "old-term".into(),
        term: "hello".into(),
        reading: None,
        gloss: "你好".into(),
        note: None,
    };
    // A legacy sidecar that still carries its own glossary (no longer written by the app).
    tokio::fs::write(
        dir.join("editor.json"),
        serde_json::to_vec(&serde_json::json!({ "version": 1, "glossary": [term.clone()] }))
            .unwrap(),
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO projects(project_id,title,authors_json,source_lang,target_lang,dir_path) \
         VALUES (?, 'Legacy', '[]', 'en', 'zh-CN', ?)",
    )
    .bind(&id)
    .bind(dir.to_string_lossy().as_ref())
    .execute(&store.pool)
    .await
    .unwrap();
    store.migrate_legacy().await.unwrap();
    store.migrate_legacy().await.unwrap();
    assert_eq!(store.list().await.unwrap()[0].book_id, id);
    assert_eq!(store.list().await.unwrap().len(), 1);
    // The legacy sidecar glossary is migrated once into the book's terms.
    assert_eq!(
        readings::get(&store.pool, &id).await.unwrap().terms[0].gloss,
        term.gloss
    );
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
    seed_term(&store.pool, &book.book_id).await;
    let mut manifest = store.manifest(&book.book_id).await.unwrap();
    let chapter = store
        .chapter(&book.book_id, &manifest.chapters[0].file)
        .await
        .unwrap();
    seed_correction(
        &store.pool,
        &book.book_id,
        &chapter.chapter_id,
        &chapter.blocks[0].sentences[0].id,
    )
    .await;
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
    assert!(
        copied.terms.is_empty(),
        "AI glossaries must not travel with srpkg files"
    );
    assert_eq!(copied.corrections[0].reading, "にほんご");
    assert_eq!(
        readings::get(&store.pool, &book.book_id)
            .await
            .unwrap()
            .terms[0]
            .gloss,
        "日语"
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

#[tokio::test]
async fn page_progress_roundtrips_text_and_note_locations() {
    let (root, store) = store().await;
    let preview = store.prepare("book.srpkg", package()).await.unwrap();
    let book = store
        .commit(&preview.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    let location = progress::ReadingLocation {
        sentence_id: Some("s1".into()),
        offset: 12,
        note_id: None,
        text_kind: progress::ReadingTextKind::Source,
    };
    progress::save(
        &store.pool,
        &book.book_id,
        "chapter",
        Some("block"),
        0.0,
        Some(&location),
    )
    .await
    .unwrap();
    let saved = progress::get(&store.pool, &book.book_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.sentence_id.as_deref(), Some("s1"));
    assert_eq!(saved.text_offset, 12);
    assert_eq!(saved.text_kind, progress::ReadingTextKind::Source);
    let translated = progress::ReadingLocation {
        sentence_id: Some("s1".into()),
        offset: 35,
        note_id: None,
        text_kind: progress::ReadingTextKind::Translation,
    };
    progress::save(
        &store.pool,
        &book.book_id,
        "chapter",
        Some("block"),
        0.0,
        Some(&translated),
    )
    .await
    .unwrap();
    let saved = progress::get(&store.pool, &book.book_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.text_kind, progress::ReadingTextKind::Translation);
    assert_eq!(saved.text_offset, 35);
    let note = progress::ReadingLocation {
        sentence_id: None,
        offset: 500,
        note_id: Some("note1".into()),
        text_kind: progress::ReadingTextKind::Source,
    };
    progress::save(
        &store.pool,
        &book.book_id,
        "chapter",
        Some("block"),
        0.0,
        Some(&note),
    )
    .await
    .unwrap();
    let saved = progress::get(&store.pool, &book.book_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.note_id.as_deref(), Some("note1"));
    assert_eq!(saved.text_offset, 500);
    assert_eq!(saved.sentence_id, None);
    let legacy: progress::ReadingLocation =
        serde_json::from_value(serde_json::json!({"sentenceId":"s1","offset":3})).unwrap();
    assert_eq!(legacy.text_kind, progress::ReadingTextKind::Source);
    assert!(serde_json::from_value::<progress::ReadingLocation>(
        serde_json::json!({"offset":0,"textKind":"invalid"})
    )
    .is_err());
    cleanup(root, store).await;
}

async fn editable_book(store: &BookStore) -> BookRecord {
    let preview = store.prepare("book.srpkg", package()).await.unwrap();
    store
        .commit(&preview.import_id, options("ja"))
        .await
        .unwrap()
        .book
}
fn collection(name: &str) -> crate::db::glossaries::GlossaryCollection {
    crate::db::glossaries::GlossaryCollection {
        id: String::new(),
        name: name.into(),
        revision: 0,
        entries: vec![crate::editor::GlossaryEntry {
            id: "term".into(),
            term: "日本語".into(),
            reading: Some("にほんご".into()),
            gloss: name.into(),
            note: None,
        }],
    }
}
fn modify_backup(bytes: Vec<u8>, edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut reader = SafeZipReader::open(bytes).unwrap();
    let manifest = reader.manifest().clone();
    let mut builder = PackageBuilder::new(&manifest).unwrap();
    for meta in &manifest.chapters {
        let chapter: Chapter =
            serde_json::from_slice(&reader.read_chapter_raw(&meta.file).unwrap()).unwrap();
        builder.add_chapter(&meta.file, &chapter).unwrap();
    }
    let mut private: serde_json::Value =
        serde_json::from_slice(&reader.read_entry("suzuread-backup.json").unwrap().unwrap())
            .unwrap();
    edit(&mut private);
    builder
        .add_asset(
            "suzuread-backup.json",
            &serde_json::to_vec(&private).unwrap(),
        )
        .unwrap();
    builder.finish().unwrap()
}
#[tokio::test]
async fn glossary_revisions_and_links_are_atomic() {
    use crate::db::glossaries as g;
    let (root, store) = store().await;
    let book = editable_book(&store).await;
    let a = g::save(&store.pool, collection("A")).await.unwrap();
    let mut stale = collection("stale");
    stale.id = a.id.clone();
    stale.revision = 0;
    assert!(g::save(&store.pool, stale).await.is_err());
    g::link(&store.pool, &book.book_id, std::slice::from_ref(&a.id))
        .await
        .unwrap();
    assert!(g::link(&store.pool, &book.book_id, &["missing".into()])
        .await
        .is_err());
    assert_eq!(
        g::workspace(&store.pool, &book.book_id)
            .await
            .unwrap()
            .linked_ids,
        vec![a.id.clone()]
    );
    assert!(g::delete(&store.pool, &a.id, 0).await.is_err());
    g::delete(&store.pool, &a.id, a.revision).await.unwrap();
    assert!(g::workspace(&store.pool, &book.book_id)
        .await
        .unwrap()
        .linked_ids
        .is_empty());
    cleanup(root, store).await;
}
#[tokio::test]
async fn backup_roundtrip_preserves_content_and_private_state_without_overwriting_shared_data() {
    use crate::db::glossaries as g;
    let (root, store) = store().await;
    let original = editable_book(&store).await;
    let manifest = store.manifest(&original.book_id).await.unwrap();
    let file = &manifest.chapters[0].file;
    let project = original.project_id.as_deref().unwrap();
    let dir = store.project_dir(project).unwrap();
    let mut chapter = store.chapter(&original.book_id, file).await.unwrap();
    let sentence_id = chapter.blocks[0].sentences[0].id.clone();
    let block_id = chapter.blocks[0].id.clone();
    chapter.blocks[0].sentences[0].ruby = serde_json::from_value(
        serde_json::json!([{"id":"ruby","start":0,"end":3,"text":"ことば","style":"above"}]),
    )
    .unwrap();
    chapter.blocks[0].notes=serde_json::from_value(serde_json::json!([{"id":"note","text":"私有注释示例","anchor":null,"ranges":[{"sentence_id":sentence_id,"start":0,"end":3}]}])).unwrap();
    write_json(&dir.join(file), &chapter).await.unwrap();
    let mut editor = EditorState::default();
    editor.sentences.insert(
        sentence_id.clone(),
        crate::editor::SentenceEditState {
            text_modified: true,
            ..Default::default()
        },
    );
    editor.current_position = Some(crate::editor::EditPosition {
        chapter_file: file.clone(),
        block_id: Some(block_id.clone()),
        sentence_id: Some(sentence_id.clone()),
    });
    write_json(&dir.join("editor.json"), &editor).await.unwrap();
    let a = g::save(&store.pool, collection("A")).await.unwrap();
    let b = g::save(&store.pool, collection("B")).await.unwrap();
    g::link(
        &store.pool,
        &original.book_id,
        &[b.id.clone(), a.id.clone()],
    )
    .await
    .unwrap();
    progress::save(
        &store.pool,
        &original.book_id,
        &chapter.chapter_id,
        Some(&block_id),
        0.0,
        Some(&progress::ReadingLocation {
            sentence_id: Some(sentence_id.clone()),
            offset: 2,
            note_id: None,
            text_kind: progress::ReadingTextKind::Translation,
        }),
    )
    .await
    .unwrap();
    let bytes = store.backup(&original.book_id).await.unwrap();
    let restored = store.restore_backup(bytes).await.unwrap();
    assert_ne!(restored.book_id, original.book_id);
    assert_ne!(restored.project_id, original.project_id);
    let restored_manifest = store.manifest(&restored.book_id).await.unwrap();
    let restored_file = &restored_manifest.chapters[0].file;
    let restored_chapter = store
        .chapter(&restored.book_id, restored_file)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&restored_chapter).unwrap(),
        serde_json::to_value(&chapter).unwrap()
    );
    let restored_dir = store
        .project_dir(restored.project_id.as_deref().unwrap())
        .unwrap();
    let copied_editor: EditorState = read_json(&restored_dir.join("editor.json")).await.unwrap();
    assert!(copied_editor.sentences[&sentence_id].text_modified);
    assert_eq!(
        copied_editor.current_position.unwrap().chapter_file,
        *restored_file
    );
    let position = progress::get(&store.pool, &restored.book_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(position.text_offset, 2);
    assert_eq!(position.text_kind, progress::ReadingTextKind::Translation);
    let workspace = g::workspace(&store.pool, &restored.book_id).await.unwrap();
    assert_eq!(workspace.linked_ids.len(), 2);
    assert!(workspace
        .linked_ids
        .iter()
        .all(|id| id != &a.id && id != &b.id));
    assert_eq!(
        workspace
            .collections
            .iter()
            .find(|c| c.id == workspace.linked_ids[0])
            .unwrap()
            .entries[0]
            .gloss,
        "B"
    );
    assert_eq!(
        g::workspace(&store.pool, &original.book_id)
            .await
            .unwrap()
            .linked_ids,
        vec![b.id, a.id]
    );
    assert_eq!(
        serde_json::to_value(store.chapter(&original.book_id, file).await.unwrap()).unwrap(),
        serde_json::to_value(chapter).unwrap()
    );
    cleanup(root, store).await;
}
#[tokio::test]
async fn backup_carries_the_ai_session_in_order() {
    use crate::db::ai_turns;
    let (root, store) = store().await;
    let original = editable_book(&store).await;
    let manifest = store.manifest(&original.book_id).await.unwrap();
    let meta = &manifest.chapters[0];
    let ask = |text: &str| {
        serde_json::json!({
            "ask": { "kind": "question", "text": text, "focusSentenceId": null },
            "chapterFile": meta.file,
            "position": { "blockId": "b1", "sentenceId": null },
            "focusTranslation": null,
            "source": null,
        })
        .to_string()
    };
    let book = &original.book_id;
    let first = ai_turns::insert(&store.pool, book, &meta.id, &ask("一"), "r")
        .await
        .unwrap();
    ai_turns::finish(
        &store.pool,
        first,
        "r",
        "答一 [P1]",
        "done",
        Some(r#"{"refs":{"1":"b1"},"finishReason":"stop"}"#),
    )
    .await
    .unwrap();
    let second = ai_turns::insert(&store.pool, book, &meta.id, &ask("二"), "r")
        .await
        .unwrap();
    ai_turns::finish(&store.pool, second, "r", "半截", "cancelled", None)
        .await
        .unwrap();
    // Still being answered: there is nothing to keep yet.
    ai_turns::insert(&store.pool, book, &meta.id, &ask("三"), "r")
        .await
        .unwrap();

    let bytes = store.backup(book).await.unwrap();
    let restored = store.restore_backup(bytes.clone()).await.unwrap();
    let restored_file = store.manifest(&restored.book_id).await.unwrap().chapters[0]
        .file
        .clone();
    let turns = ai_turns::list(&store.pool, &restored.book_id)
        .await
        .unwrap();
    let summary: Vec<_> = turns
        .iter()
        .map(|turn| (turn.answer.as_str(), turn.status.as_str()))
        .collect();
    assert_eq!(summary, [("答一 [P1]", "done"), ("半截", "cancelled")]);
    assert!(turns[0].id > second && turns[0].id < turns[1].id);
    let asked: serde_json::Value = serde_json::from_str(&turns[0].ask_json).unwrap();
    assert_eq!(asked["chapterFile"], restored_file.as_str());
    assert_eq!(asked["ask"]["text"], "一");
    let saved_meta: serde_json::Value =
        serde_json::from_str(turns[0].meta_json.as_deref().unwrap()).unwrap();
    assert_eq!(saved_meta["refs"]["1"], "b1");
    assert_eq!(ai_turns::list(&store.pool, book).await.unwrap().len(), 3);

    // A backup from before the session existed still restores, without one.
    let older = modify_backup(bytes.clone(), |value| {
        value.as_object_mut().unwrap().remove("aiTurns");
    });
    let older = store.restore_backup(older).await.unwrap();
    assert!(ai_turns::list(&store.pool, &older.book_id)
        .await
        .unwrap()
        .is_empty());
    // A turn pointing outside the book fails the restore and leaves no copy behind.
    let books = store.list().await.unwrap().len();
    let broken = modify_backup(bytes, |value| {
        value["aiTurns"][0]["ask"]["chapterFile"] = "missing.json".into()
    });
    assert!(store.restore_backup(broken).await.is_err());
    assert_eq!(store.list().await.unwrap().len(), books);
    cleanup(root, store).await;
}
#[tokio::test]
async fn invalid_backups_and_database_failure_leave_no_partial_copy() {
    use crate::db::glossaries as g;
    let (root, store) = store().await;
    let original = editable_book(&store).await;
    let collection = g::save(&store.pool, collection("shared")).await.unwrap();
    g::link(&store.pool, &original.book_id, &[collection.id])
        .await
        .unwrap();
    let bytes = store.backup(&original.book_id).await.unwrap();
    for corrupted in [
        modify_backup(bytes.clone(), |value| value["version"] = 999.into()),
        modify_backup(bytes.clone(), |value| {
            value["editor"]["currentPosition"] = serde_json::json!({"chapterFile":"missing.json"})
        }),
    ] {
        assert!(store.restore_backup(corrupted).await.is_err());
        assert_eq!(store.list().await.unwrap().len(), 1);
        assert_eq!(
            g::workspace(&store.pool, &original.book_id)
                .await
                .unwrap()
                .collections
                .len(),
            1
        );
    }
    sqlx::query("CREATE TRIGGER fail_restore BEFORE INSERT ON glossary_collections BEGIN SELECT RAISE(ABORT, 'injected failure'); END;").execute(&store.pool).await.unwrap();
    assert!(store.restore_backup(bytes).await.is_err());
    assert_eq!(store.list().await.unwrap().len(), 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM projects")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let mut files = tokio::fs::read_dir(root.join("projects")).await.unwrap();
    let mut directories = 0;
    while files.next_entry().await.unwrap().is_some() {
        directories += 1;
    }
    assert_eq!(directories, 1);
    cleanup(root, store).await;
}
#[test]
fn text_export_orders_notes_by_anchor_and_preserves_image_translations() {
    use super::text_export::{chapter_text, TextFormat};
    let chapter:Chapter=serde_json::from_value(serde_json::json!({"chapter_id":"ch","blocks":[
        {"id":"b","type":"paragraph","sentences":[{"id":"s","text":"猫。犬。","ruby":[{"id":"r","start":0,"end":1,"text":"ねこ","style":"above"}]}],
        "notes":[{"id":"late","text":"犬的注释","ranges":[{"sentence_id":"s","start":2,"end":3}]}, {"id":"early","text":"猫的注释","ranges":[{"sentence_id":"s","start":0,"end":1}]}]},
        {"id":"image","type":"image","image":{"src":"assets/a.png","caption":"原图注"},"translation":{"text":"图片译文","translator":"human"}}
    ]})).unwrap();
    let text = chapter_text(&chapter, "章", TextFormat::Txt, true);
    assert!(text.contains("猫（ねこ）〔1〕。犬〔2〕。"));
    assert!(text.contains("〔1〕 猫的注释"));
    assert!(text.contains("图片译文"));
    assert!(!chapter_text(&chapter, "章", TextFormat::Txt, false).contains("图片译文"));
    assert!(chapter_text(&chapter, "[章]", TextFormat::Markdown, true).contains("## \\[章\\]"));
}
#[tokio::test]
async fn imported_legacy_terms_get_an_independent_collection_after_migration() {
    let (root, store) = store().await;
    let mut draft = draft_package(package()).unwrap();
    draft.manifest.extensions = serde_json::json!({"suzuread":{"schemaVersion":1,"bookReadings":{"terms":[{"id":1,"term":"日本語","reading":"にほんご","gloss":"日语","note":null}],"corrections":[]}}});
    let mut builder = PackageBuilder::new(&draft.manifest).unwrap();
    for (file, chapter) in draft.chapters {
        builder.add_chapter(&file, &chapter).unwrap();
    }
    let preview = store
        .prepare("legacy.srpkg", builder.finish().unwrap())
        .await
        .unwrap();
    let book = store
        .commit(&preview.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    let workspace = crate::db::glossaries::workspace(&store.pool, &book.book_id)
        .await
        .unwrap();
    assert_eq!(workspace.linked_ids.len(), 1);
    assert_eq!(workspace.collections[0].entries[0].gloss, "日语");
    cleanup(root, store).await;
}

#[test]
fn text_import_export_preserves_blank_line_characters_and_trailing_space() {
    let source = "\n \t\n  一行。 二句。 \n次の行\n \t\n\n最後。\n\n  ";
    let draft = draft_text("space.txt", source.as_bytes().to_vec()).unwrap();
    let chapter = &draft.chapters[0].1;
    let text = super::text_export::chapter_text(
        chapter,
        "正文",
        super::text_export::TextFormat::Txt,
        false,
    );
    assert_eq!(text, format!("正文\n\n{source}"));
    let mut builder = PackageBuilder::new(&draft.manifest).unwrap();
    builder.add_chapter(&draft.chapters[0].0, chapter).unwrap();
    let mut reader = SafeZipReader::open(builder.finish().unwrap()).unwrap();
    validate::full_check(&mut reader).unwrap();
    let reopened: Chapter =
        serde_json::from_slice(&reader.read_chapter_raw(&draft.chapters[0].0).unwrap()).unwrap();
    assert_eq!(
        super::text_export::chapter_text(
            &reopened,
            "正文",
            super::text_export::TextFormat::Txt,
            false
        ),
        text
    );
}

/// Legacy rows written by the removed "本书词表 / 读音修订" UI.
async fn seed_term(pool: &sqlx::SqlitePool, library_id: &str) {
    sqlx::query("INSERT INTO book_terms(library_id,term,reading,gloss) VALUES (?, '日本語', 'にほんご', '日语')")
        .bind(library_id).execute(pool).await.unwrap();
}
async fn seed_correction(
    pool: &sqlx::SqlitePool,
    library_id: &str,
    chapter_id: &str,
    sentence_id: &str,
) {
    sqlx::query("INSERT INTO reading_corrections(library_id,chapter_id,sentence_id,start_utf16,end_utf16,surface,reading) VALUES (?, ?, ?, 0, 3, '日本語', 'にほんご')")
        .bind(library_id).bind(chapter_id).bind(sentence_id).execute(pool).await.unwrap();
}

/// A spec 2.3 package: marks, an inline image, block layout and a separator.
fn rich_package() -> (Vec<u8>, serde_json::Value) {
    let chapter = serde_json::json!({"chapter_id":"ch001","blocks":[
        {"id":"ch001-b001","type":"paragraph","layout":{"align":"center","start_indent":2.0,"text_indent":-1.0,"scale":1.4,"font":"gothic","no_wrap":true},
         "sentences":[{"id":"ch001-b001-s001","text":"外〓字です。",
            "marks":[{"start":0,"end":3,"kind":"bold"},{"start":3,"end":5,"kind":"emphasis","style":"sesame"}],
            "inline_images":[{"start":1,"end":2,"src":"assets/gaiji.png","alt":"〓"}]}]},
        {"id":"ch001-b002","type":"separator"},
        {"id":"ch001-b003","type":"paragraph","sentences":[{"id":"ch001-b003-s001","text":"次。"}]}
    ]});
    let mut draft = draft_text("rich.txt", "x".as_bytes().to_vec()).unwrap();
    let parsed: Chapter = serde_json::from_value(chapter).unwrap();
    draft.manifest.chapters[0].file = "content/ch001.json".into();
    let mut builder = PackageBuilder::new(&draft.manifest).unwrap();
    builder.add_chapter("content/ch001.json", &parsed).unwrap();
    builder
        .add_asset("assets/gaiji.png", b"gaiji-bytes")
        .unwrap();
    // Compare against the content as the app writes it, minus the renamed asset path.
    let mut expected = serde_json::to_value(&parsed).unwrap();
    expected["blocks"][0]["sentences"][0]["inline_images"][0]["src"] = serde_json::Value::Null;
    (builder.finish().unwrap(), expected)
}

fn without_asset_src(chapter: &Chapter) -> serde_json::Value {
    let mut value = serde_json::to_value(chapter).unwrap();
    value["blocks"][0]["sentences"][0]["inline_images"][0]["src"] = serde_json::Value::Null;
    value
}

#[tokio::test]
async fn rich_content_and_inline_assets_survive_import_backup_and_restore() {
    let (root, store) = store().await;
    let (bytes, expected) = rich_package();
    let preview = store.prepare("rich.srpkg", bytes).await.unwrap();
    let book = store
        .commit(&preview.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    let manifest = store.manifest(&book.book_id).await.unwrap();
    let chapter = store
        .chapter(&book.book_id, &manifest.chapters[0].file)
        .await
        .unwrap();
    assert_eq!(without_asset_src(&chapter), expected);
    let src = &chapter.blocks[0].sentences[0].inline_images[0].src;
    assert!(
        src.starts_with("assets/image"),
        "inline image path is normalized: {src}"
    );
    assert_eq!(
        store.asset(&book.book_id, src).await.unwrap(),
        b"gaiji-bytes"
    );

    let restored = store
        .restore_backup(store.backup(&book.book_id).await.unwrap())
        .await
        .unwrap();
    let manifest = store.manifest(&restored.book_id).await.unwrap();
    let copy = store
        .chapter(&restored.book_id, &manifest.chapters[0].file)
        .await
        .unwrap();
    assert_eq!(without_asset_src(&copy), expected);
    let src = &copy.blocks[0].sentences[0].inline_images[0].src;
    assert_eq!(
        store.asset(&restored.book_id, src).await.unwrap(),
        b"gaiji-bytes"
    );
    cleanup(root, store).await;
}

#[test]
fn text_export_writes_a_fixed_separator() {
    use super::text_export::{chapter_text, TextFormat};
    let chapter: Chapter = serde_json::from_value(serde_json::json!({"chapter_id":"ch","blocks":[
        {"id":"a","type":"paragraph","sentences":[{"id":"s1","text":"前。"}]},
        {"id":"sep","type":"separator"},
        {"id":"b","type":"paragraph","sentences":[{"id":"s2","text":"后。"}]}
    ]}))
    .unwrap();
    assert!(chapter_text(&chapter, "章", TextFormat::Txt, false).contains("前。\n\n* * *\n\n后。"));
    assert!(
        chapter_text(&chapter, "章", TextFormat::Markdown, false).contains("前。\n\n---\n\n后。")
    );
}

fn write(sentence_id: &str, text: &str, translator: &str) -> TranslationWrite {
    serde_json::from_value(serde_json::json!({
        "sentenceId": sentence_id, "text": text, "translator": translator
    }))
    .unwrap()
}

#[tokio::test]
async fn apply_translations_follow_fill_expected_and_clear_rules() {
    let (root, store) = store().await;
    let p = store
        .prepare("t.txt", "一つ目。二つ目。三つ目。".as_bytes().to_vec())
        .await
        .unwrap();
    let book = store
        .commit(&p.import_id, options("ja"))
        .await
        .unwrap()
        .book;
    let id = book.book_id.clone();
    let file = store.manifest(&id).await.unwrap().chapters[0].file.clone();
    let sentences = |chapter: &Chapter| -> Vec<(String, Option<(String, String)>)> {
        chapter
            .blocks
            .iter()
            .flat_map(|b| b.sentences.iter())
            .map(|s| {
                let t = s.translation.as_ref().map(|t| {
                    let kind = serde_json::to_value(t.translator).unwrap();
                    (t.text.clone(), kind.as_str().unwrap().to_owned())
                });
                (s.id.clone(), t)
            })
            .collect()
    };
    let ids: Vec<String> = sentences(&store.chapter(&id, &file).await.unwrap())
        .into_iter()
        .map(|(sid, _)| sid)
        .collect();
    assert_eq!(ids.len(), 3);
    let (s1, s2, s3) = (&ids[0], &ids[1], &ids[2]);

    // Reader typing, plus an unknown id that is skipped.
    let applied = store
        .apply_translations(
            &id,
            &file,
            &[write(s1, "甲", "human"), write("nope", "x", "human")],
        )
        .await
        .unwrap();
    assert_eq!(applied, vec![s1.clone()]);

    // Background fill skips the translated sentence and fills the empty one.
    let mut fill1 = write(s1, "AI 甲", "ai");
    fill1.only_if_empty = true;
    let mut fill2 = write(s2, "AI 乙", "ai");
    fill2.only_if_empty = true;
    let applied = store
        .apply_translations(&id, &file, &[fill1, fill2])
        .await
        .unwrap();
    assert_eq!(applied, vec![s2.clone()]);

    // An accepted suggestion lands only on the text it was compared with.
    let mut stale = write(s1, "建议", "ai");
    stale.expected = Some("旧的".into());
    assert!(store
        .apply_translations(&id, &file, &[stale])
        .await
        .unwrap()
        .is_empty());
    let mut fresh = write(s1, "建议", "ai");
    fresh.expected = Some("甲".into());
    let mut from_empty = write(s3, "丙", "ai");
    from_empty.expected = Some(String::new());
    let applied = store
        .apply_translations(&id, &file, &[fresh, from_empty])
        .await
        .unwrap();
    assert_eq!(applied, vec![s1.clone(), s3.clone()]);

    let state = sentences(&store.chapter(&id, &file).await.unwrap());
    assert_eq!(state[0].1, Some(("建议".into(), "ai".into())));
    assert_eq!(state[1].1, Some(("AI 乙".into(), "ai".into())));
    assert_eq!(state[2].1, Some(("丙".into(), "ai".into())));

    // Blank text clears; foreign or unsafe chapter paths are rejected.
    store
        .apply_translations(&id, &file, &[write(s2, "  ", "human")])
        .await
        .unwrap();
    assert_eq!(
        sentences(&store.chapter(&id, &file).await.unwrap())[1].1,
        None
    );
    assert!(store
        .apply_translations(&id, "content/none.json", &[])
        .await
        .is_err());
    assert!(store
        .apply_translations(&id, "../manifest.json", &[])
        .await
        .is_err());

    // Concurrent writers on the same chapter both survive (project lock).
    let (one, three) = (
        [write(s1, "并发一", "human")],
        [write(s3, "并发三", "human")],
    );
    let (a, b) = tokio::join!(
        store.apply_translations(&id, &file, &one),
        store.apply_translations(&id, &file, &three),
    );
    a.unwrap();
    b.unwrap();
    let state = sentences(&store.chapter(&id, &file).await.unwrap());
    assert_eq!(state[0].1, Some(("并发一".into(), "human".into())));
    assert_eq!(state[2].1, Some(("并发三".into(), "human".into())));
    cleanup(root, store).await;
}
