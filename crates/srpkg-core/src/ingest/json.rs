//! 目录输入的章节 JSON → [`Chapter`]。
//!
//! `srpkg pack <dir>` 的每个 `content/*.json` 走这里解析。放在 srpkg-core 而非 CLI：
//! App 内「打包/重打包目录」也要复用同一套解析，两边对输入格式的理解须一致。
//!
//! 按字段探测两种输入形态：
//! - **完整格式**（含 `blocks`）：作者已手写句层（含 token 注音 / 逐句译文），直接反序列化采用，
//!   打包器不改动其句划分。精校内容走这条。
//! - **源格式**（含 `paragraphs`）：仅有整段原文，用 [`crate::split_sentences`] 自动分句，
//!   token / 译文留空（待分词器 / AI 后续加工）。刚导入未加工的书走这条。
//!
//! 两个顶层字段都缺则报错（避免把结构错误的文件静默打成空章）。

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::manifest::{Block, BlockType, Chapter, ImagePayload};

use super::{text_block, RawLine, RawParagraph};

/// 解析一份目录输入的章节 JSON 为 [`Chapter`]。
///
/// 含 `blocks` → 完整格式，直接采用；含 `paragraphs` → 源格式，自动分句；都无则报错。
pub fn load_chapter(raw: &[u8]) -> Result<Chapter> {
    let value: serde_json::Value =
        serde_json::from_slice(raw).map_err(|e| Error::Convert(format!("not valid JSON: {e}")))?;

    if value.get("blocks").is_some() {
        let chapter: Chapter = serde_json::from_value(value)
            .map_err(|e| Error::Convert(format!("invalid full-format chapter: {e}")))?;
        return Ok(chapter);
    }
    if value.get("paragraphs").is_some() {
        let src: SourceChapter = serde_json::from_value(value)
            .map_err(|e| Error::Convert(format!("invalid source-format chapter: {e}")))?;
        return Ok(build_chapter_from_source(src));
    }
    Err(Error::Convert(
        "chapter must contain either `blocks` (full format) or `paragraphs` (source format)".into(),
    ))
}

/// 源格式章节：只有整段原文，分句 / 分词 / 翻译都由打包器或后续流程补齐。
#[derive(Debug, Deserialize)]
struct SourceChapter {
    chapter_id: String,
    #[serde(default)]
    paragraphs: Vec<SourceParagraph>,
}

/// 源格式段落。`kind` 缺省为 `paragraph`；`image` 段落带 `src`，其余带 `text`。
#[derive(Debug, Deserialize)]
struct SourceParagraph {
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
    // 图片段落字段。
    #[serde(default)]
    src: Option<String>,
    #[serde(default)]
    alt: Option<String>,
    #[serde(default)]
    caption: Option<String>,
}

fn default_kind() -> String {
    "paragraph".into()
}

/// 把源格式章节转成完整 [`Chapter`]：文本段自动分句成句层，图片段转图片块。
///
/// 块 id = `{chapter_id}-b{NNN}`，序号按**段落原始位置**（含图片段与被跳过的空段都占号），
/// 保证同一输入重打包产出的 id 稳定。文本段的建句逻辑复用 [`text_block`]。
fn build_chapter_from_source(src: SourceChapter) -> Chapter {
    let mut blocks = Vec::new();

    for (bi, para) in src.paragraphs.into_iter().enumerate() {
        let block_id = format!("{}-b{:03}", src.chapter_id, bi + 1);

        if para.kind == "image" {
            blocks.push(Block {
                id: block_id,
                block_type: BlockType::Image,
                sentences: vec![],
                image: Some(ImagePayload {
                    src: para.src.unwrap_or_default(),
                    alt: para.alt,
                    caption: para.caption,
                    width: None,
                    height: None,
                }),
                translation: None,
                notes: vec![],
                gap_before: 0,
                source_spacing: None,
                layout: None,
            });
            continue;
        }

        let block_type = match para.kind.as_str() {
            "heading" => BlockType::Heading,
            "note" => BlockType::Note,
            _ => BlockType::Paragraph,
        };

        // 一段整文 = 单行 RawParagraph（indent=false）：走 text_block 自动分句，
        // 得到与旧 CLI 逐字段一致的句层（line_start = 首句，indent 恒 false）。
        // 分句为空（纯空白段）时 text_block 返回 None，跳过（校验会拒无句文本块）。
        let para = RawParagraph::new(
            block_type,
            vec![RawLine::new(para.text.unwrap_or_default(), false)],
        );
        if let Some(block) = text_block(&block_id, &para) {
            blocks.push(block);
        }
    }

    Chapter {
        chapter_id: src.chapter_id,
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_format_is_used_as_is() {
        let raw = br#"{
            "chapter_id": "ch01",
            "blocks": [
                {
                    "id": "ch01-b001",
                    "type": "paragraph",
                    "sentences": [
                        { "id": "ch01-b001-s001", "text": "hola.", "tokens": [], "translation": null }
                    ]
                }
            ]
        }"#;
        let chapter = load_chapter(raw).unwrap();
        assert_eq!(chapter.chapter_id, "ch01");
        assert_eq!(chapter.blocks.len(), 1);
        assert_eq!(chapter.blocks[0].id, "ch01-b001");
        assert_eq!(chapter.blocks[0].sentences.len(), 1);
    }

    #[test]
    fn source_format_auto_splits_sentences() {
        let raw = br#"{
            "chapter_id": "ch01",
            "paragraphs": [
                { "kind": "paragraph", "text": "First. Second." }
            ]
        }"#;
        let chapter = load_chapter(raw).unwrap();
        assert_eq!(chapter.blocks.len(), 1);
        let block = &chapter.blocks[0];
        assert_eq!(block.id, "ch01-b001");
        assert_eq!(block.block_type, BlockType::Paragraph);
        assert_eq!(block.sentences.len(), 2);
        // 首句 line_start，续句非行首；均不缩进（源格式一段整文）。
        assert!(block.sentences[0].line_start);
        assert!(!block.sentences[1].line_start);
        assert!(block.sentences.iter().all(|s| !s.indent));
        // 句 id 跨句连续编号。
        assert_eq!(block.sentences[0].id, "ch01-b001-s001");
        assert_eq!(block.sentences[1].id, "ch01-b001-s002");
    }

    #[test]
    fn image_paragraph_becomes_image_block() {
        let raw = br#"{
            "chapter_id": "ch01",
            "paragraphs": [
                { "kind": "image", "src": "assets/img/flower.png", "alt": "flower", "caption": "a flower" }
            ]
        }"#;
        let chapter = load_chapter(raw).unwrap();
        assert_eq!(chapter.blocks.len(), 1);
        let block = &chapter.blocks[0];
        assert_eq!(block.block_type, BlockType::Image);
        assert!(block.sentences.is_empty());
        let img = block.image.as_ref().unwrap();
        assert_eq!(img.src, "assets/img/flower.png");
        assert_eq!(img.alt.as_deref(), Some("flower"));
        assert_eq!(img.caption.as_deref(), Some("a flower"));
    }

    #[test]
    fn block_index_counts_original_paragraph_position() {
        // 图片段与被跳过的空文本段都占用序号，保证 id 随段落位置稳定。
        let raw = br#"{
            "chapter_id": "ch01",
            "paragraphs": [
                { "kind": "image", "src": "assets/a.png" },
                { "kind": "paragraph", "text": "   " },
                { "kind": "paragraph", "text": "Real text." }
            ]
        }"#;
        let chapter = load_chapter(raw).unwrap();
        // 空白段被跳过：只剩图片块 + 第三段的文本块。
        assert_eq!(chapter.blocks.len(), 2);
        assert_eq!(chapter.blocks[0].id, "ch01-b001"); // 图片
        assert_eq!(chapter.blocks[1].id, "ch01-b003"); // 第三段（b002 是被跳过的空段）
    }

    #[test]
    fn missing_both_fields_errors() {
        let raw = br#"{ "chapter_id": "ch01" }"#;
        assert!(load_chapter(raw).is_err());
    }

    #[test]
    fn kind_defaults_and_maps_block_type() {
        let raw = br#"{
            "chapter_id": "ch01",
            "paragraphs": [
                { "kind": "heading", "text": "Title." },
                { "kind": "note", "text": "A note." },
                { "text": "Default kind." }
            ]
        }"#;
        let chapter = load_chapter(raw).unwrap();
        assert_eq!(chapter.blocks[0].block_type, BlockType::Heading);
        assert_eq!(chapter.blocks[1].block_type, BlockType::Note);
        assert_eq!(chapter.blocks[2].block_type, BlockType::Paragraph);
    }
}
