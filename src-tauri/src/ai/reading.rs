//! 阅读页的问答：请求类型、按书存档的会话与一次问答的完整流程（计划 §5.1、§5.2）。
//!
//! 阅读页只提交"书 + 章 + 位置 + 问什么"；正文、术语、会话历史都在这里读取，
//! 上下文由 [`context`] 拼接。一问一答存为 `ai_turns` 的一行：开始时插入（重试时复用），
//! 结束时只按 id 更新这一行，所以停止后立即再问、回答途中清空都不会错配。

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use srpkg_core::manifest::{Chapter, Manifest, Sentence};

use super::{
    context::{self, BookInfo, PastTurn, ReadingContext, SentenceAt, Turn},
    openai_compatible::StreamEnd,
    prompt::is_blank,
    saved_credentials, AiRole, AiService, ChatChunk, ChatRegistration,
};
use crate::{
    books::BookStore,
    db::{
        ai_turns::{self, TurnRow},
        glossaries,
    },
    error::{AppError, Result},
};

/// 每本书的会话被清空过几次。新提问在读章之前记下这个数，插入时在同一把锁里再核对：
/// 清空之前开始、读完章节时会话已被清空的提问不再入库，对话不会在清空后重新出现。
#[derive(Default)]
pub(super) struct Sessions(tokio::sync::Mutex<HashMap<String, u64>>);

impl Sessions {
    async fn generation(&self, book_id: &str) -> u64 {
        self.0.lock().await.get(book_id).copied().unwrap_or(0)
    }

    /// 插入新的一轮，前提是从记下 `generation` 以来本书会话没有被清空。
    async fn insert(
        &self,
        pool: &SqlitePool,
        book_id: &str,
        generation: u64,
        chapter_id: &str,
        ask_json: &str,
        request_id: &str,
    ) -> Result<i64> {
        let generations = self.0.lock().await;
        if generations.get(book_id).copied().unwrap_or(0) != generation {
            return Err(AppError::Other("对话已清空".into()));
        }
        ai_turns::insert(pool, book_id, chapter_id, ask_json, request_id).await
    }

    async fn clear(&self, pool: &SqlitePool, book_id: &str) -> Result<()> {
        let mut generations = self.0.lock().await;
        ai_turns::clear(pool, book_id).await?;
        *generations.entry(book_id.to_owned()).or_default() += 1;
        Ok(())
    }
}

/// 作为历史最多读取的轮数（实际放多少由预算决定）。
const MAX_HISTORY_ROWS: i64 = 200;

/// 读者的位置：焦点所在块与句；没有焦点时是滚动位置所在的块。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub block_id: String,
    #[serde(default)]
    pub sentence_id: Option<String>,
}

/// 读者这一轮问的是什么。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ReadingAsk {
    Sentence {
        sentence_id: String,
    },
    Word {
        surface: String,
        #[serde(default)]
        lemma: Option<String>,
        #[serde(default)]
        reading: Option<String>,
        sentence_id: String,
    },
    /// 划选的一段，可以跨句跨段；截断点取选区末端所在段的末尾。
    Passage {
        text: String,
        start_sentence_id: String,
        end_sentence_id: String,
    },
    Question {
        text: String,
        #[serde(default)]
        focus_sentence_id: Option<String>,
    },
    /// 请 AI 改进这一句的译文（译文框上的「AI 建议」）。
    Improve {
        sentence_id: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingChatRequest {
    /// 前端生成的请求 ID，用于取消；仅允许 `[A-Za-z0-9_-]`。
    pub request_id: String,
    pub book_id: String,
    pub chapter_file: String,
    pub position: Position,
    /// 译文框里还没提交的译文，覆盖磁盘上的值。
    #[serde(default)]
    pub focus_translation: Option<String>,
    pub ask: ReadingAsk,
}

/// 存进 `ai_turns.ask_json` 的提问：问什么、在哪里问，以及当时的原文快照。
/// 重试按这里的章节和位置重新构建上下文；作为历史时直接用快照，不依赖章节后来的改动。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnAsk {
    pub ask: ReadingAsk,
    pub chapter_file: String,
    pub position: Position,
    #[serde(default)]
    pub focus_translation: Option<String>,
    /// 被问的原文：那一句、划选的段落，或自由提问时读者正在看的句子。
    #[serde(default)]
    pub source: Option<String>,
}

/// `ai_turns.meta_json`。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct TurnMeta {
    /// 回答里的段落标签 n → 块 id，按提问时读到的章节解析。
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    refs: BTreeMap<u32, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finish_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl TurnMeta {
    /// 读不出来的元数据当作空的：这一轮仍然显示，只是没有引用和结束原因。
    fn parse(raw: Option<&str>) -> Self {
        raw.and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default()
    }
}

/// 一轮在本书备份里的样子：不带 id，恢复时由新书重新编号（计划 §5.2「备份」）。
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTurn {
    chapter_id: String,
    ask: TurnAsk,
    answer: String,
    status: String,
    #[serde(default)]
    meta: TurnMeta,
    #[serde(default)]
    compressed: bool,
    created_at: String,
}

/// 备份：本书已经结束的各轮，从旧到新。还在回答的一轮没有结果，不进备份。
pub async fn export_session(pool: &SqlitePool, book_id: &str) -> Result<Vec<SavedTurn>> {
    let mut turns = Vec::new();
    for row in ai_turns::list(pool, book_id).await? {
        let Ok(ask) = serde_json::from_str(&row.ask_json) else {
            continue;
        };
        if row.status == "pending" {
            continue;
        }
        turns.push(SavedTurn {
            chapter_id: row.chapter_id,
            ask,
            answer: row.answer,
            status: row.status,
            meta: TurnMeta::parse(row.meta_json.as_deref()),
            compressed: row.compressed,
            created_at: row.created_at,
        });
    }
    Ok(turns)
}

/// 恢复：按原顺序插入新书，提问所在的章节换成恢复后的路径（`chapter_files`：旧路径 → 新路径）。
pub async fn import_session(
    conn: &mut SqliteConnection,
    book_id: &str,
    turns: Vec<SavedTurn>,
    chapter_files: &HashMap<&str, &str>,
) -> Result<()> {
    let invalid = || AppError::Other("备份中的对话记录无效".into());
    for mut turn in turns {
        if !matches!(turn.status.as_str(), "done" | "cancelled" | "error") {
            return Err(invalid());
        }
        turn.ask.chapter_file = chapter_files
            .get(turn.ask.chapter_file.as_str())
            .ok_or_else(invalid)?
            .to_string();
        let row = TurnRow {
            id: 0,
            chapter_id: turn.chapter_id,
            ask_json: serde_json::to_string(&turn.ask)?,
            answer: turn.answer,
            status: turn.status,
            meta_json: Some(serde_json::to_string(&turn.meta)?),
            compressed: turn.compressed,
            created_at: turn.created_at,
        };
        ai_turns::insert_restored(conn, book_id, &row).await?;
    }
    Ok(())
}

/// 会话里的一轮，给阅读页显示。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnView {
    pub id: i64,
    pub chapter_id: String,
    pub ask: TurnAsk,
    pub answer: String,
    /// `pending` / `done` / `cancelled` / `error`
    pub status: String,
    pub refs: BTreeMap<u32, String>,
    pub finish_reason: Option<String>,
    pub error: Option<String>,
    /// 已整理进读者笔记（阶段 E），按章折叠显示。
    pub compressed: bool,
    pub created_at: String,
}

/// 新提问，或重试已有的一轮。
enum Origin {
    New(Box<TurnAsk>),
    Retry(i64),
}

/// 这一轮所在的书和章。
struct Loaded {
    manifest: Manifest,
    index: usize,
    chapter: Chapter,
    brief: Option<String>,
}

impl AiService {
    /// 阅读页提问：先推送 `turn` 事件告知这一轮的 id，之后与普通对话相同。
    /// 返回存下的这一轮的 id；还没存进会话就失败时为 `None`。
    pub async fn stream_reading_chat(
        &self,
        pool: &SqlitePool,
        books: &BookStore,
        request: ReadingChatRequest,
        emit: impl FnMut(ChatChunk) -> bool,
    ) -> Option<i64> {
        let asked = TurnAsk {
            ask: request.ask,
            chapter_file: request.chapter_file,
            position: request.position,
            focus_translation: request.focus_translation,
            source: None,
        };
        let origin = Origin::New(Box::new(asked));
        self.run_reading(
            pool,
            books,
            &request.book_id,
            &request.request_id,
            origin,
            emit,
        )
        .await
    }

    /// 重试已有的一轮：复用同一行，按它存下的章节和位置重新构建上下文。
    pub async fn retry_reading_turn(
        &self,
        pool: &SqlitePool,
        books: &BookStore,
        book_id: &str,
        turn_id: i64,
        request_id: &str,
        emit: impl FnMut(ChatChunk) -> bool,
    ) -> Option<i64> {
        self.run_reading(
            pool,
            books,
            book_id,
            request_id,
            Origin::Retry(turn_id),
            emit,
        )
        .await
    }

    async fn run_reading(
        &self,
        pool: &SqlitePool,
        books: &BookStore,
        book_id: &str,
        request_id: &str,
        origin: Origin,
        mut emit: impl FnMut(ChatChunk) -> bool,
    ) -> Option<i64> {
        let begun = async {
            let registration = self.register_chat(request_id)?;
            let (turn_id, asked) =
                begin_turn(pool, books, &self.sessions, book_id, request_id, origin).await?;
            Ok::<_, AppError>((registration, turn_id, asked))
        }
        .await;
        let (registration, turn_id, asked) = match begun {
            Ok(begun) => begun,
            Err(error) => {
                emit(ChatChunk::Error {
                    message: error.to_string(),
                });
                return None;
            }
        };
        emit(ChatChunk::Turn { turn_id });

        let mut answer = String::new();
        let outcome = self
            .answer_turn(
                &registration,
                pool,
                books,
                book_id,
                turn_id,
                &asked,
                &mut answer,
                &mut emit,
            )
            .await;
        let (status, meta, terminal) = match outcome {
            Ok((StreamEnd::Finished { finish_reason }, refs)) => (
                "done",
                TurnMeta {
                    refs: refs.clone(),
                    finish_reason: finish_reason.clone(),
                    error: None,
                },
                Some(ChatChunk::Done {
                    finish_reason,
                    refs,
                }),
            ),
            Ok((StreamEnd::Cancelled, _)) => {
                ("cancelled", TurnMeta::default(), Some(ChatChunk::Cancelled))
            }
            // 前端已不再接收（页面关闭）：留下已收到的部分，读者回来可以重试。
            Ok((StreamEnd::Disconnected, _)) => ("cancelled", TurnMeta::default(), None),
            Err(error) => {
                let message = error.to_string();
                (
                    "error",
                    TurnMeta {
                        error: Some(message.clone()),
                        ..TurnMeta::default()
                    },
                    Some(ChatChunk::Error { message }),
                )
            }
        };
        let meta = serde_json::to_string(&meta).ok();
        if let Err(error) =
            ai_turns::finish(pool, turn_id, request_id, &answer, status, meta.as_deref()).await
        {
            eprintln!("saving AI turn {turn_id} failed: {error}");
        }
        if let Some(chunk) = terminal {
            emit(chunk);
        }
        Some(turn_id)
    }

    /// 构建上下文并流式回答；返回结束方式与回答里引用的段落。
    #[allow(clippy::too_many_arguments)]
    async fn answer_turn(
        &self,
        registration: &ChatRegistration<'_>,
        pool: &SqlitePool,
        books: &BookStore,
        book_id: &str,
        turn_id: i64,
        asked: &TurnAsk,
        answer: &mut String,
        emit: &mut impl FnMut(ChatChunk) -> bool,
    ) -> Result<(StreamEnd, BTreeMap<u32, String>)> {
        let loaded = load(books, book_id, asked).await?;
        let (service, api_key) = saved_credentials(pool, AiRole::Chat).await?;
        let glossary = glossaries::linked_hints(pool, book_id).await?;
        let past: Vec<(TurnAsk, String)> =
            ai_turns::history(pool, book_id, turn_id, MAX_HISTORY_ROWS)
                .await?
                .into_iter()
                .rev()
                .filter_map(|(ask, answer)| Some((serde_json::from_str(&ask).ok()?, answer)))
                .collect();
        let history: Vec<PastTurn> = past
            .iter()
            .map(|(asked, answer)| PastTurn {
                ask: &asked.ask,
                source: asked.source.as_deref(),
                answer,
            })
            .collect();

        let (cutoff, turn) = locate(&loaded.chapter, asked, loaded.brief.as_deref())?;
        let previous = match loaded.index.checked_sub(1) {
            Some(index) if context::needs_previous_chapter(&loaded.chapter, cutoff) => {
                let file = &loaded.manifest.chapters[index].file;
                books.chapter(book_id, file).await.ok()
            }
            _ => None,
        };
        let meta = &loaded.manifest.chapters[loaded.index];
        let messages = context::build(
            &ReadingContext {
                book: BookInfo {
                    title: &loaded.manifest.title,
                    authors: &loaded.manifest.authors,
                    source_lang: &loaded.manifest.source_lang,
                    target_lang: &loaded.manifest.target_lang,
                    chapter_title: &meta.title,
                },
                chapter: &loaded.chapter,
                previous_chapter: previous.as_ref(),
                cutoff,
                recap: &[],
                reader_notes: None,
                glossary: &glossary,
                history: &history,
                turn,
            },
            service.context_chars as usize,
        );

        let end = self
            .stream_registered(
                registration,
                &service,
                api_key.as_deref(),
                &messages,
                |text| {
                    answer.push_str(&text);
                    emit(ChatChunk::Delta { text })
                },
            )
            .await?;
        let refs = context::cited_blocks(answer, &loaded.chapter, cutoff)
            .into_iter()
            .collect();
        Ok((end, refs))
    }

    /// 本书的整个会话，打开阅读页时载入。
    pub async fn load_session(&self, pool: &SqlitePool, book_id: &str) -> Result<Vec<TurnView>> {
        let mut turns = Vec::new();
        for row in ai_turns::list(pool, book_id).await? {
            let Ok(ask) = serde_json::from_str(&row.ask_json) else {
                continue;
            };
            let meta = TurnMeta::parse(row.meta_json.as_deref());
            turns.push(TurnView {
                id: row.id,
                chapter_id: row.chapter_id,
                ask,
                answer: row.answer,
                status: row.status,
                refs: meta.refs,
                finish_reason: meta.finish_reason,
                error: meta.error,
                compressed: row.compressed,
                created_at: row.created_at,
            });
        }
        Ok(turns)
    }

    pub async fn clear_session(&self, pool: &SqlitePool, book_id: &str) -> Result<()> {
        self.sessions.clear(pool, book_id).await
    }
}

/// 新提问：校验、在本章里解析出原文快照，再插入一行。重试：把那一行改回 `pending`。
/// 两种情况下这一轮都改由 `request_id` 回答。
async fn begin_turn(
    pool: &SqlitePool,
    books: &BookStore,
    sessions: &Sessions,
    book_id: &str,
    request_id: &str,
    origin: Origin,
) -> Result<(i64, TurnAsk)> {
    match origin {
        Origin::New(asked) => {
            let mut asked = *asked;
            validate(&asked.ask)?;
            let generation = sessions.generation(book_id).await;
            let loaded = load(books, book_id, &asked).await?;
            asked.source = snapshot(&loaded.chapter, &asked)?;
            let chapter_id = &loaded.manifest.chapters[loaded.index].id;
            let ask_json = serde_json::to_string(&asked)?;
            let id = sessions
                .insert(pool, book_id, generation, chapter_id, &ask_json, request_id)
                .await?;
            Ok((id, asked))
        }
        Origin::Retry(id) => {
            let ask_json = ai_turns::restart(pool, book_id, id, request_id)
                .await?
                .ok_or_else(|| AppError::Other("这一轮对话已不存在".into()))?;
            Ok((id, serde_json::from_str(&ask_json)?))
        }
    }
}

fn validate(ask: &ReadingAsk) -> Result<()> {
    let blank = match ask {
        ReadingAsk::Word { surface, .. } => is_blank(surface),
        ReadingAsk::Passage { text, .. } | ReadingAsk::Question { text, .. } => is_blank(text),
        ReadingAsk::Sentence { .. } | ReadingAsk::Improve { .. } => false,
    };
    if blank {
        Err(AppError::Other("提问内容为空".into()))
    } else {
        Ok(())
    }
}

async fn load(books: &BookStore, book_id: &str, asked: &TurnAsk) -> Result<Loaded> {
    let manifest = books.manifest(book_id).await?;
    let index = manifest
        .chapters
        .iter()
        .position(|chapter| chapter.file == asked.chapter_file)
        .ok_or_else(|| AppError::Other("章节不属于本书".into()))?;
    let chapter = books.chapter(book_id, &asked.chapter_file).await?;
    let brief = match asked.ask {
        ReadingAsk::Improve { .. } => books.translation_brief(book_id).await?,
        _ => None,
    };
    Ok(Loaded {
        manifest,
        index,
        chapter,
        brief,
    })
}

/// 提问时的原文快照，之后作为历史使用。
fn snapshot(chapter: &Chapter, asked: &TurnAsk) -> Result<Option<String>> {
    let (_, turn) = locate(chapter, asked, None)?;
    Ok(Some(match turn {
        Turn::Sentence(at) | Turn::Word { at, .. } | Turn::Improve { at, .. } => at.text.to_owned(),
        Turn::Passage { text, .. } => {
            let clipped: String = text
                .trim()
                .chars()
                .take(context::MAX_PASSAGE_CHARS)
                .collect();
            clipped
        }
        Turn::Question { focus, .. } => match focus {
            Some(at) => at.text.to_owned(),
            None => return Ok(None),
        },
    }))
}

/// 在本章里找到提问涉及的句子，得到截断块和本轮提问。
fn locate<'a>(
    chapter: &'a Chapter,
    asked: &'a TurnAsk,
    brief: Option<&'a str>,
) -> Result<(usize, Turn<'a>)> {
    let at = |sentence_id: &str| -> Result<SentenceAt<'a>> {
        let (block, sentence, found) = find_sentence(chapter, sentence_id)?;
        Ok(SentenceAt {
            block,
            sentence,
            text: &found.text,
            translation: current_translation(asked, found),
        })
    };
    Ok(match &asked.ask {
        ReadingAsk::Sentence { sentence_id } => {
            let at = at(sentence_id)?;
            (at.block, Turn::Sentence(at))
        }
        ReadingAsk::Word {
            surface,
            lemma,
            reading,
            sentence_id,
        } => {
            let at = at(sentence_id)?;
            (
                at.block,
                Turn::Word {
                    surface,
                    lemma: lemma.as_deref(),
                    reading: reading.as_deref(),
                    at,
                },
            )
        }
        ReadingAsk::Passage {
            text,
            start_sentence_id,
            end_sentence_id,
        } => {
            let start = find_sentence(chapter, start_sentence_id)?;
            let end = find_sentence(chapter, end_sentence_id)?;
            let (first, last) = if start.0 <= end.0 {
                (start, end)
            } else {
                (end, start)
            };
            (
                last.0,
                Turn::Passage {
                    first_block: first.0,
                    last_block: last.0,
                    last_sentence: last.1,
                    text,
                },
            )
        }
        ReadingAsk::Question {
            text,
            focus_sentence_id,
        } => match focus_sentence_id {
            Some(sentence_id) => {
                let at = at(sentence_id)?;
                (
                    at.block,
                    Turn::Question {
                        text,
                        focus: Some(at),
                    },
                )
            }
            None => {
                let block = chapter
                    .blocks
                    .iter()
                    .position(|block| block.id == asked.position.block_id)
                    .ok_or_else(|| AppError::Other("读到的段落已不在本章，可能已被修改".into()))?;
                (block, Turn::Question { text, focus: None })
            }
        },
        ReadingAsk::Improve { sentence_id } => {
            let at = at(sentence_id)?;
            (at.block, Turn::Improve { at, brief })
        }
    })
}

fn find_sentence<'a>(chapter: &'a Chapter, id: &str) -> Result<(usize, usize, &'a Sentence)> {
    chapter
        .blocks
        .iter()
        .enumerate()
        .find_map(|(block, item)| {
            item.sentences
                .iter()
                .position(|sentence| sentence.id == id)
                .map(|index| (block, index, &item.sentences[index]))
        })
        .ok_or_else(|| AppError::Other("提问的句子已不在本章，可能已被修改".into()))
}

/// 读者正在编辑的那一句用译文框里的草稿，其余用磁盘上的译文。
fn current_translation<'a>(asked: &'a TurnAsk, sentence: &'a Sentence) -> Option<&'a str> {
    if asked.position.sentence_id.as_deref() == Some(sentence.id.as_str()) {
        if let Some(draft) = &asked.focus_translation {
            return Some(draft);
        }
    }
    sentence.translation.as_ref().map(|t| t.text.as_str())
}

#[cfg(test)]
mod tests;
