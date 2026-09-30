use super::*;

pub(crate) async fn fixture(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(root.join("ecdict.sqlite3"))
                .create_if_missing(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT); INSERT INTO meta VALUES('schema_version','1');
      CREATE TABLE entries(id INTEGER PRIMARY KEY,word TEXT,normalized TEXT,phonetic TEXT,definition TEXT,translation TEXT,pos TEXT,exchange TEXT);
      CREATE INDEX words ON entries(normalized);
      CREATE TABLE forms(form TEXT,entry_id INTEGER); CREATE INDEX variants ON forms(form);
      INSERT INTO entries VALUES(1,'hello','hello','həˈləʊ','a greeting','你好','int.',''),
      (2,'run','run','rʌn','move quickly','跑','v.','p:ran/i:running'),
      (3,'don''t','don''t','','do not','不要','',''),(4,'mother-in-law','mother-in-law','','spouse mother','岳母','','');
      INSERT INTO forms VALUES('ran',2),('running',2);").execute(&pool).await.unwrap();
    pool.close().await;
}

#[tokio::test]
async fn lookup_normalizes_unicode_case_and_indexed_inflections() {
    let root = std::env::temp_dir().join(format!("ecdict-fixture-{}", uuid::Uuid::new_v4()));
    fixture(&root).await;
    let lexicon = EnglishLexicon::open(&root).await.unwrap();
    assert_eq!(
        lexicon.lookup("zh-CN", "ＨＥＬＬＯ", None).await.unwrap()[0].senses[0].glosses[0].text,
        "你好"
    );
    assert_eq!(
        lexicon.lookup("en", "hello", None).await.unwrap()[0].senses[0].glosses[0].language,
        "eng"
    );
    let variant = lexicon.lookup("zh", "RUNNING", None).await.unwrap();
    assert_eq!(variant[0].headwords, ["run"]);
    assert_eq!(variant[0].match_kind, "lemma");
    assert_eq!(
        lexicon.lookup("en", "don’t", None).await.unwrap()[0].headwords,
        ["don't"]
    );
    assert_eq!(
        lexicon
            .lookup("en", "mother-in-law", None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(lexicon
        .lookup("en", "absent word", None)
        .await
        .unwrap()
        .is_empty());
    lexicon.close().await;
    std::fs::remove_dir_all(root).unwrap();
}
