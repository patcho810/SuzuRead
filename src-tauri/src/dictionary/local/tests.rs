use super::*;
use std::io::Write;

async fn fixture_archive(root: &Path, language: &str) -> PathBuf {
    let dir = root.join(format!("fixture-{language}"));
    crate::lexicon_en::tests::fixture(&dir).await;
    tokio::fs::write(dir.join("LICENSE.txt"), "MIT fixture")
        .await
        .unwrap();
    let source = serde_json::json!({"schemaVersion":1,"engine":"ecdict-sqlite","language":language,"version":"test1","sourceUrl":"https://github.com/skywind3000/ECDICT","sourceSha256":"a".repeat(64),"licenseName":"MIT","licenseUrl":"https://github.com/skywind3000/ECDICT/blob/master/LICENSE"});
    tokio::fs::write(
        dir.join("SOURCE.json"),
        serde_json::to_vec(&source).unwrap(),
    )
    .await
    .unwrap();
    let path = root.join(format!("{language}.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for file in ["ecdict.sqlite3", "LICENSE.txt", "SOURCE.json"] {
        zip.start_file(file, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&std::fs::read(dir.join(file)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap();
    path
}

#[tokio::test]
async fn local_install_offline_query_and_invalid_update_preserve_previous() {
    let root = std::env::temp_dir().join(format!("ecdict-install-{}", Uuid::new_v4()));
    let pool = crate::db::init_pool(&root.join("app.sqlite"))
        .await
        .unwrap();
    let manager = DictionaryManager::new(&root, pool.clone()).unwrap();
    let caps = manager.capabilities().await.unwrap();
    assert_eq!(caps[1].tokenizer.status, "ready");
    assert_eq!(caps[1].lexicon.status, "missing");
    assert!(matches!(
        manager.lookup_english("zh", "hello", None).await.unwrap(),
        LookupWordResult::MissingDictionary { .. }
    ));
    let archive = fixture_archive(&root, "en").await;
    let installed = manager
        .install_local_with_progress(&archive, |_, _, _| Ok(()))
        .await
        .unwrap();
    assert!(installed.installed.is_some());
    assert!(matches!(
        manager.lookup_english("zh", "running", None).await.unwrap(),
        LookupWordResult::Ok { .. }
    ));
    // A local-only install remains visible even with an empty online catalog.
    assert_eq!(manager.list_resources().await.unwrap().len(), 1);
    let invalid = fixture_archive(&root, "ja").await;
    assert!(manager
        .install_local_with_progress(&invalid, |_, _, _| Ok(()))
        .await
        .is_err());
    assert!(matches!(
        manager.lookup_english("zh", "hello", None).await.unwrap(),
        LookupWordResult::Ok { .. }
    ));
    assert_eq!(
        manager.capabilities().await.unwrap()[1].lexicon.status,
        "ready"
    );
    assert!(manager.installs.lock().await.is_empty());
    // Replacing with the same version also releases cached SQLite handles on Windows.
    manager
        .install_local_with_progress(&archive, |_, _, _| Ok(()))
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER reject_update BEFORE UPDATE ON installed_dictionaries BEGIN SELECT RAISE(FAIL,'test activation failure'); END").execute(&pool).await.unwrap();
    assert!(manager
        .install_local_with_progress(&archive, |_, _, _| Ok(()))
        .await
        .is_err());
    assert!(matches!(
        manager.lookup_english("zh", "hello", None).await.unwrap(),
        LookupWordResult::Ok { .. }
    ));
    sqlx::query("DROP TRIGGER reject_update")
        .execute(&pool)
        .await
        .unwrap();
    manager.remove("en-ecdict").await.unwrap();
    assert!(matches!(
        manager.lookup_english("zh", "hello", None).await.unwrap(),
        LookupWordResult::MissingDictionary { .. }
    ));
    drop(manager);
    pool.close().await;
    crate::test_support::remove_test_dir(&root).await;
}

#[tokio::test]
#[ignore = "requires SUZUREAD_ECDICT_ZIP pointing at the built real ECDICT archive"]
async fn real_ecdict_install_and_offline_lookup() {
    let archive = PathBuf::from(std::env::var("SUZUREAD_ECDICT_ZIP").unwrap());
    let root = std::env::temp_dir().join(format!("ecdict-golden-{}", Uuid::new_v4()));
    let pool = crate::db::init_pool(&root.join("app.sqlite"))
        .await
        .unwrap();
    let manager = DictionaryManager::new(&root, pool.clone()).unwrap();
    manager
        .install_local_with_progress(&archive, |_, _, _| Ok(()))
        .await
        .unwrap();
    // No HTTP calls: new manager reconstructs all state from installed files + DB.
    drop(manager);
    let manager = DictionaryManager::new(&root, pool.clone()).unwrap();
    for (query, expected) in [
        ("HELLO", "hello"),
        ("running", "run"),
        ("went", "go"),
        ("children", "child"),
        ("mother-in-law", "mother-in-law"),
    ] {
        let LookupWordResult::Ok { entries, source } =
            manager.lookup_english("zh-CN", query, None).await.unwrap()
        else {
            panic!("not found: {query}");
        };
        assert_eq!(source, "ECDICT");
        assert!(
            entries
                .iter()
                .any(|e| e.headwords.iter().any(|w| w.eq_ignore_ascii_case(expected))),
            "{query}"
        );
        assert!(entries
            .iter()
            .flat_map(|e| &e.senses)
            .flat_map(|s| &s.glosses)
            .any(|g| g.language == "zh"));
    }
    manager.remove("en-ecdict").await.unwrap();
    drop(manager);
    pool.close().await;
    crate::test_support::remove_test_dir(&root).await;
}
