use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::{
    ai::test_server::{write_all, write_sse_head, TestServer},
    books::{ImportOptions, WordMode},
    db::{self, ai_services::StoredAiService, settings::StoredAiSettings},
};

struct Fixture {
    root: PathBuf,
    pool: SqlitePool,
    books: BookStore,
    ai: AiService,
    book_id: String,
    chapter_file: String,
    /// Sentence ids of the chapter's paragraphs, in order.
    sentences: Vec<String>,
    blocks: Vec<String>,
}

impl Fixture {
    async fn new() -> Self {
        let root = std::env::temp_dir().join(format!("suzuread-reading-{}", uuid::Uuid::new_v4()));
        let pool = db::init_pool(&root.join("test.sqlite")).await.unwrap();
        let books = BookStore::new(&root, pool.clone());
        let text = "国境の長いトンネルを抜けると雪国であった。\n\n夜の底が白くなった。\n\n未読の段落：犯人は駅長だった。";
        let preview = books
            .prepare("book.txt", text.as_bytes().to_vec())
            .await
            .unwrap();
        let imported = books
            .commit(
                &preview.import_id,
                ImportOptions {
                    title: "雪国".into(),
                    authors: vec![],
                    source_lang: "ja".into(),
                    target_lang: "zh-CN".into(),
                    word_mode: WordMode::Sentence,
                },
            )
            .await
            .unwrap();
        let book_id = imported.book.book_id;
        let manifest = books.manifest(&book_id).await.unwrap();
        let chapter_file = manifest.chapters[0].file.clone();
        let chapter = books.chapter(&book_id, &chapter_file).await.unwrap();
        let blocks = chapter.blocks.iter().map(|b| b.id.clone()).collect();
        let sentences = chapter
            .blocks
            .iter()
            .map(|b| b.sentences[0].id.clone())
            .collect();
        Self {
            root,
            pool,
            books,
            ai: AiService::new().unwrap(),
            book_id,
            chapter_file,
            sentences,
            blocks,
        }
    }

    /// Points the chat service at a one-shot server that streams `answer`.
    async fn answer_with(&self, answer: &'static str) -> TestServer {
        let server = TestServer::start(move |stream| {
            write_sse_head(stream);
            let delta =
                json!({ "choices": [{ "delta": { "content": answer }, "finish_reason": "stop" }] });
            write_all(
                stream,
                format!("data: {delta}\n\ndata: [DONE]\n\n").as_bytes(),
            );
        });
        db::ai_services::upsert(
            &self.pool,
            &StoredAiService {
                id: "test".into(),
                name: "test".into(),
                connection: StoredAiSettings {
                    base_url: server.base_url.clone(),
                    model: "m".into(),
                    no_auth: true,
                },
                context_chars: 32_000,
            },
        )
        .await
        .unwrap();
        server
    }

    fn request(&self, id: &str, ask: ReadingAsk, paragraph: usize) -> ReadingChatRequest {
        ReadingChatRequest {
            request_id: id.into(),
            book_id: self.book_id.clone(),
            chapter_file: self.chapter_file.clone(),
            position: Position {
                block_id: self.blocks[paragraph].clone(),
                sentence_id: Some(self.sentences[paragraph].clone()),
            },
            focus_translation: None,
            ask,
        }
    }

    fn sentence(&self, paragraph: usize) -> ReadingAsk {
        ReadingAsk::Sentence {
            sentence_id: self.sentences[paragraph].clone(),
        }
    }

    /// Also checks the command's result: the id of the turn its `turn` event announced, if any.
    async fn ask(&self, request: ReadingChatRequest) -> Vec<ChatChunk> {
        let mut chunks = Vec::new();
        let saved = self
            .ai
            .stream_reading_chat(&self.pool, &self.books, request, |chunk| {
                chunks.push(chunk);
                true
            })
            .await;
        let announced = chunks.iter().find_map(|chunk| match chunk {
            ChatChunk::Turn { turn_id } => Some(*turn_id),
            _ => None,
        });
        assert_eq!(saved, announced);
        chunks
    }

    async fn cleanup(self) {
        self.pool.close().await;
        drop(self.books);
        crate::test_support::remove_test_dir(&self.root).await;
    }
}

/// The JSON body the model received.
fn sent_messages(raw: &str) -> Vec<serde_json::Value> {
    let body = &raw[raw.find("\r\n\r\n").unwrap() + 4..];
    let value: serde_json::Value = serde_json::from_str(body).unwrap();
    value["messages"].as_array().unwrap().clone()
}

#[tokio::test]
async fn an_answered_question_is_saved_with_its_paragraph_links() {
    let f = Fixture::new().await;
    let server = f
        .answer_with("【译文】夜空下一片白茫茫。见 [P1] 和 [P3]。")
        .await;
    let mut request = f.request("r1", f.sentence(1), 1);
    request.focus_translation = Some("草稿译文".into());
    let chunks = f.ask(request).await;
    let raw = server.finish().await;

    let [ChatChunk::Turn { turn_id }, ChatChunk::Delta { .. }, ChatChunk::Done { refs, .. }] =
        chunks.as_slice()
    else {
        panic!("{chunks:?}");
    };
    assert_eq!(refs.get(&1), Some(&f.blocks[0]));
    let sent = sent_messages(&raw);
    let all = serde_json::to_string(&sent).unwrap();
    assert!(all.contains("夜の底が白くなった。"));
    assert!(
        all.contains("草稿译文"),
        "the unsaved draft is the current translation"
    );
    assert!(
        !all.contains("未読"),
        "text after the reader's paragraph was sent"
    );
    assert_eq!(sent[0]["role"], "system");

    let session = f.ai.load_session(&f.pool, &f.book_id).await.unwrap();
    assert_eq!(session.len(), 1);
    let turn = &session[0];
    assert_eq!(turn.id, *turn_id);
    assert_eq!(turn.status, "done");
    assert!(turn.answer.starts_with("【译文】"));
    assert_eq!(turn.ask.source.as_deref(), Some("夜の底が白くなった。"));
    // [P3] lies beyond the cutoff (paragraph 2), so only [P1] becomes a link.
    assert_eq!(turn.refs.iter().collect::<Vec<_>>(), [(&1, &f.blocks[0])]);
    f.cleanup().await;
}

#[tokio::test]
async fn later_questions_carry_earlier_answers_but_not_folded_or_failed_ones() {
    let f = Fixture::new().await;
    let server = f.answer_with("第一轮回答").await;
    f.ask(f.request("r1", f.sentence(0), 0)).await;
    server.finish().await;
    // A folded turn (phase E) and a failed turn never become history.
    let folded = ai_turns::insert(
        &f.pool,
        &f.book_id,
        "c",
        &serde_json::to_string(&TurnAsk {
            ask: f.sentence(0),
            chapter_file: f.chapter_file.clone(),
            position: Position {
                block_id: f.blocks[0].clone(),
                sentence_id: None,
            },
            focus_translation: None,
            source: None,
        })
        .unwrap(),
        "r",
    )
    .await
    .unwrap();
    ai_turns::finish(&f.pool, folded, "r", "已压缩的回答", "done", None)
        .await
        .unwrap();
    sqlx::query("UPDATE ai_turns SET compressed = 1 WHERE id = ?")
        .bind(folded)
        .execute(&f.pool)
        .await
        .unwrap();

    let server = f.answer_with("第二轮回答").await;
    f.ask(f.request(
        "r2",
        ReadingAsk::Question {
            text: "这里的主语是谁？".into(),
            focus_sentence_id: Some(f.sentences[1].clone()),
        },
        1,
    ))
    .await;
    let sent = sent_messages(&server.finish().await);
    let contents: Vec<&str> = sent
        .iter()
        .map(|m| m["content"].as_str().unwrap())
        .collect();
    assert_eq!(
        contents.len(),
        4,
        "system, earlier question, earlier answer, this question"
    );
    assert!(contents[1].contains("国境の長いトンネル"));
    assert_eq!(contents[2], "第一轮回答");
    assert!(contents[3].starts_with("读者读到 [P2]"));
    assert!(!contents.iter().any(|c| c.contains("已压缩的回答")));
    f.cleanup().await;
}

#[tokio::test]
async fn retry_reuses_the_row_and_the_place_it_was_asked() {
    let f = Fixture::new().await;
    // No service yet: the question is saved with its error, ready to retry.
    let chunks = f.ask(f.request("r1", f.sentence(0), 0)).await;
    let [ChatChunk::Turn { turn_id }, ChatChunk::Error { message }] = chunks.as_slice() else {
        panic!("{chunks:?}");
    };
    assert!(message.contains("尚未配置"));
    let session = f.ai.load_session(&f.pool, &f.book_id).await.unwrap();
    assert_eq!(
        (session[0].status.as_str(), session[0].error.is_some()),
        ("error", true)
    );

    let server = f.answer_with("重试后的回答").await;
    let mut retried = Vec::new();
    f.ai.retry_reading_turn(&f.pool, &f.books, &f.book_id, *turn_id, "r2", |chunk| {
        retried.push(chunk);
        true
    })
    .await;
    let sent = sent_messages(&server.finish().await);
    assert!(matches!(retried.first(), Some(ChatChunk::Turn { turn_id: id }) if id == turn_id));
    assert!(matches!(retried.last(), Some(ChatChunk::Done { .. })));
    // Rebuilt at the stored position: paragraph 1 is the cutoff, paragraph 2 never sent.
    let all = serde_json::to_string(&sent).unwrap();
    assert!(all.contains("读者读到 [P1]") && !all.contains("夜の底"));

    let session = f.ai.load_session(&f.pool, &f.book_id).await.unwrap();
    assert_eq!(session.len(), 1);
    assert_eq!(session[0].answer, "重试后的回答");
    assert_eq!(session[0].status, "done");
    assert_eq!(session[0].error, None);
    f.cleanup().await;
}

#[tokio::test]
async fn late_results_never_pair_with_the_wrong_question_or_come_back_after_clearing() {
    let f = Fixture::new().await;
    let ask_json = |paragraph: usize| {
        serde_json::to_string(&TurnAsk {
            ask: f.sentence(paragraph),
            chapter_file: f.chapter_file.clone(),
            position: Position {
                block_id: f.blocks[paragraph].clone(),
                sentence_id: None,
            },
            focus_translation: None,
            source: None,
        })
        .unwrap()
    };
    // Stop, then ask again at once: the stopped answer lands after the new question.
    let first = ai_turns::insert(&f.pool, &f.book_id, "c", &ask_json(0), "r")
        .await
        .unwrap();
    let second = ai_turns::insert(&f.pool, &f.book_id, "c", &ask_json(1), "r")
        .await
        .unwrap();
    ai_turns::finish(&f.pool, second, "r", "答二", "done", None)
        .await
        .unwrap();
    ai_turns::finish(&f.pool, first, "r", "答一（部分）", "cancelled", None)
        .await
        .unwrap();
    let session = f.ai.load_session(&f.pool, &f.book_id).await.unwrap();
    let pairs: Vec<(Option<&str>, &str)> = session
        .iter()
        .map(|turn| {
            (
                turn.ask.position.block_id.as_str().into(),
                turn.answer.as_str(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            (Some(f.blocks[0].as_str()), "答一（部分）"),
            (Some(f.blocks[1].as_str()), "答二")
        ]
    );

    // Clearing mid-answer: the late result finds no row to write into.
    let pending = ai_turns::insert(&f.pool, &f.book_id, "c", &ask_json(0), "r")
        .await
        .unwrap();
    f.ai.clear_session(&f.pool, &f.book_id).await.unwrap();
    ai_turns::finish(&f.pool, pending, "r", "迟到的回答", "done", None)
        .await
        .unwrap();
    assert!(f
        .ai
        .load_session(&f.pool, &f.book_id)
        .await
        .unwrap()
        .is_empty());
    let mut chunks = Vec::new();
    let saved =
        f.ai.retry_reading_turn(&f.pool, &f.books, &f.book_id, pending, "r9", |chunk| {
            chunks.push(chunk);
            true
        })
        .await;
    assert_eq!(saved, None);
    assert!(
        matches!(chunks.as_slice(), [ChatChunk::Error { message }] if message.contains("不存在"))
    );
    f.cleanup().await;
}

#[tokio::test]
async fn bad_asks_are_rejected_before_anything_is_saved() {
    let f = Fixture::new().await;
    for ask in [
        ReadingAsk::Sentence {
            sentence_id: "gone".into(),
        },
        ReadingAsk::Question {
            text: "  ".into(),
            focus_sentence_id: None,
        },
    ] {
        let chunks = f.ask(f.request("r1", ask, 0)).await;
        assert!(
            matches!(chunks.as_slice(), [ChatChunk::Error { .. }]),
            "{chunks:?}"
        );
    }
    let mut other_book = f.request("r1", f.sentence(0), 0);
    other_book.chapter_file = "content/elsewhere.json".into();
    assert!(matches!(
        f.ask(other_book).await.as_slice(),
        [ChatChunk::Error { .. }]
    ));
    assert!(f
        .ai
        .load_session(&f.pool, &f.book_id)
        .await
        .unwrap()
        .is_empty());
    f.cleanup().await;
}

#[tokio::test]
async fn answers_interrupted_by_closing_the_app_become_retryable_errors() {
    let f = Fixture::new().await;
    let ask = serde_json::to_string(&TurnAsk {
        ask: f.sentence(0),
        chapter_file: f.chapter_file.clone(),
        position: Position {
            block_id: f.blocks[0].clone(),
            sentence_id: None,
        },
        focus_translation: None,
        source: None,
    })
    .unwrap();
    ai_turns::insert(&f.pool, &f.book_id, "c", &ask, "r")
        .await
        .unwrap();
    ai_turns::interrupt_pending(&f.pool).await.unwrap();
    let session = f.ai.load_session(&f.pool, &f.book_id).await.unwrap();
    assert_eq!(session[0].status, "error");
    assert!(session[0].error.as_deref().unwrap().contains("关闭"));
    // Deleting the book takes its session with it.
    f.books.delete(&f.book_id).await.unwrap();
    assert!(ai_turns::list(&f.pool, &f.book_id)
        .await
        .unwrap()
        .is_empty());
    f.cleanup().await;
}

/// A stored ask; these tests only look at which rows exist and what they hold.
const ASK: &str = r#"{"ask":{"kind":"question","text":"谁？","focusSentenceId":null},"chapterFile":"c.json","position":{"blockId":"b"}}"#;

#[tokio::test]
async fn a_question_begun_before_a_clear_is_not_saved_after_it() {
    let f = Fixture::new().await;
    let sessions = Sessions::default();
    // The question records the session's generation, then reads its chapter; the reader
    // clears the conversation meanwhile.
    let generation = sessions.generation(&f.book_id).await;
    sessions.clear(&f.pool, &f.book_id).await.unwrap();
    let late = sessions
        .insert(&f.pool, &f.book_id, generation, "c", ASK, "r1")
        .await;
    assert!(late.is_err());
    assert!(ai_turns::list(&f.pool, &f.book_id)
        .await
        .unwrap()
        .is_empty());

    let generation = sessions.generation(&f.book_id).await;
    sessions
        .insert(&f.pool, &f.book_id, generation, "c", ASK, "r2")
        .await
        .unwrap();
    assert_eq!(ai_turns::list(&f.pool, &f.book_id).await.unwrap().len(), 1);
    f.cleanup().await;
}

#[tokio::test]
async fn only_the_request_answering_a_turn_can_finish_it() {
    let f = Fixture::new().await;
    let id = ai_turns::insert(&f.pool, &f.book_id, "c", ASK, "stopped")
        .await
        .unwrap();
    // Stopped, then retried at once: the retry takes the row over.
    ai_turns::restart(&f.pool, &f.book_id, id, "retry")
        .await
        .unwrap()
        .unwrap();
    ai_turns::finish(&f.pool, id, "retry", "重试的回答", "done", None)
        .await
        .unwrap();
    // The stopped request's cancellation lands last and must not overwrite it.
    ai_turns::finish(&f.pool, id, "stopped", "半截", "cancelled", None)
        .await
        .unwrap();
    let rows = ai_turns::list(&f.pool, &f.book_id).await.unwrap();
    assert_eq!(rows[0].answer, "重试的回答");
    assert_eq!(rows[0].status, "done");
    f.cleanup().await;
}
