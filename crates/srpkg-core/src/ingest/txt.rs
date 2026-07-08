//! 纯文本（`.txt`）→ [`RawChapter`] 解析。
//!
//! txt 无结构信息，只能靠约定还原章节 / 段落：
//! - **章节**：整行匹配「章节标题正则」的行视为章标题，开启新章。首个标题之前的
//!   内容（若有）归入一个「前言」章。全篇无标题命中时，整篇作为单章。
//! - **段落**：章内正文按**空行**分段（一个或多个连续空行为界）；段内的换行合并成
//!   一段连续文本（交给 [`split_sentences`] 再分句）。
//!
//! 编码假定为 UTF-8（读文件侧负责，必要时先转码）；开头的 BOM 会被去掉。
//! CRLF / CR 统一按行拆分。
//!
//! [`split_sentences`]: crate::split_sentences

use regex::Regex;

use crate::error::{Error, Result};
use crate::manifest::BlockType;

use super::{RawChapter, RawParagraph};

/// 默认章节标题正则：覆盖常见中日式章节写法。
///
/// 命中示例：`第一章`、`第12章`、`第三十回`、`第 2 节 标题`、`序章`、`卷一`、
/// `Chapter 3`、`Chapter III: Title`。整行匹配（允许标题文字跟在后面）。
pub const DEFAULT_CHAPTER_PATTERN: &str = r"^\s*(第\s*[0-9一二三四五六七八九十百千零两]+\s*[章节節回卷話话篇部]|序章|序|楔子|卷\s*[0-9一二三四五六七八九十]+|Chapter\s+[0-9IVXLCDM]+|CHAPTER\s+[0-9IVXLCDM]+)(\s|:|：|、|\.|$)";

/// txt 解析选项。
#[derive(Debug, Clone)]
pub struct TxtOptions {
    /// 章节标题正则（整行匹配）。`None` 用 [`DEFAULT_CHAPTER_PATTERN`]。
    pub chapter_pattern: Option<String>,
    /// 首个章节标题前的内容归入的章标题（默认「前言」）。
    pub preface_title: String,
    /// 单章（全篇无标题命中）时的章标题（默认「正文」）。
    pub single_chapter_title: String,
}

impl Default for TxtOptions {
    fn default() -> Self {
        Self {
            chapter_pattern: None,
            preface_title: "前言".to_string(),
            single_chapter_title: "正文".to_string(),
        }
    }
}

/// 把 txt 全文解析成章节列表。
///
/// 空输入 / 全空白返回空 `Vec`（调用方据此报「无可读内容」）。
pub fn parse(text: &str, options: &TxtOptions) -> Result<Vec<RawChapter>> {
    let pattern = options
        .chapter_pattern
        .as_deref()
        .unwrap_or(DEFAULT_CHAPTER_PATTERN);
    let heading_re = Regex::new(pattern)
        .map_err(|e| Error::Convert(format!("invalid chapter pattern `{pattern}`: {e}")))?;

    let normalized = strip_bom(text);

    // 累积状态：当前章标题 + 已完成段落 + 正在累积的段落行。
    let mut chapters: Vec<RawChapter> = Vec::new();
    let mut cur_title: Option<String> = None;
    let mut cur_paragraphs: Vec<RawParagraph> = Vec::new();
    let mut para_lines: Vec<String> = Vec::new();

    // 把正在累积的行收成一个段落，追加到当前章。
    let flush_para = |para_lines: &mut Vec<String>, paragraphs: &mut Vec<RawParagraph>| {
        if para_lines.is_empty() {
            return;
        }
        let text = para_lines.join("").trim().to_string();
        para_lines.clear();
        if !text.is_empty() {
            paragraphs.push(RawParagraph::new(BlockType::Paragraph, text));
        }
    };

    // 结束当前章，推入 chapters（无内容的章直接丢弃）。
    let flush_chapter = |title: Option<String>,
                         paragraphs: &mut Vec<RawParagraph>,
                         chapters: &mut Vec<RawChapter>,
                         preface_title: &str| {
        if paragraphs.is_empty() {
            return;
        }
        chapters.push(RawChapter {
            title: title.unwrap_or_else(|| preface_title.to_string()),
            paragraphs: std::mem::take(paragraphs),
        });
    };

    for raw_line in normalized.lines() {
        let line = raw_line.trim_end_matches('\r');

        if heading_re.is_match(line) {
            // 命中章标题：先收尾当前段落与当前章，再开启新章。
            flush_para(&mut para_lines, &mut cur_paragraphs);
            flush_chapter(
                cur_title.take(),
                &mut cur_paragraphs,
                &mut chapters,
                &options.preface_title,
            );
            cur_title = Some(line.trim().to_string());
            continue;
        }

        if line.trim().is_empty() {
            // 空行 = 段落分隔。
            flush_para(&mut para_lines, &mut cur_paragraphs);
        } else {
            // 段内行：保留原文并补一个空格，避免跨行的词粘连（CJK 影响小，拉丁必要）。
            para_lines.push(format!("{} ", line.trim()));
        }
    }

    // 收尾最后的段落与章。
    flush_para(&mut para_lines, &mut cur_paragraphs);
    flush_chapter(
        cur_title.take(),
        &mut cur_paragraphs,
        &mut chapters,
        &options.preface_title,
    );

    // 全篇无标题命中 → 单章，给它一个正文标题（前面会以 preface_title 入章，改名）。
    if chapters.len() == 1 && chapters[0].title == options.preface_title {
        chapters[0].title = options.single_chapter_title.clone();
    }

    Ok(chapters)
}

/// 去掉 UTF-8 BOM（`\u{feff}`），其余原样返回。
fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(chapters: &[RawChapter]) -> Vec<String> {
        chapters.iter().map(|c| c.title.clone()).collect()
    }

    #[test]
    fn no_heading_is_single_chapter() {
        let chapters = parse("これは本文です。\n\n二つ目の段落。", &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["正文"]);
        assert_eq!(chapters[0].paragraphs.len(), 2);
    }

    #[test]
    fn splits_on_cjk_headings() {
        let text = "第一章\n本文一。\n\n第二章\n本文二。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["第一章", "第二章"]);
        assert_eq!(chapters[0].paragraphs.len(), 1);
        assert_eq!(chapters[1].paragraphs.len(), 1);
    }

    #[test]
    fn heading_with_trailing_title() {
        let text = "第一章 はじまり\n本文。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["第一章 はじまり"]);
    }

    #[test]
    fn content_before_first_heading_is_preface() {
        let text = "まえがきの段落。\n\n第一章\n本文。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["前言", "第一章"]);
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        let text = "段落一。\n\n\n段落二。\n\n段落三。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 3);
    }

    #[test]
    fn wrapped_lines_join_into_one_paragraph() {
        let text = "第一章\nline one\nline two\n\nnext para";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 2);
        assert_eq!(chapters[0].paragraphs[0].text, "line one line two");
    }

    #[test]
    fn strips_bom() {
        let text = "\u{feff}第一章\n本文。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["第一章"]);
    }

    #[test]
    fn handles_crlf() {
        let text = "第一章\r\n本文一。\r\n\r\n第二章\r\n本文二。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["第一章", "第二章"]);
    }

    #[test]
    fn english_chapter_headings() {
        let text = "Chapter 1\nHello world.\n\nChapter 2\nGoodbye.";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(titles(&chapters), vec!["Chapter 1", "Chapter 2"]);
    }

    #[test]
    fn empty_input_yields_no_chapters() {
        assert!(parse("", &TxtOptions::default()).unwrap().is_empty());
        assert!(parse("   \n\n  ", &TxtOptions::default()).unwrap().is_empty());
    }

    #[test]
    fn invalid_pattern_errors() {
        let opts = TxtOptions {
            chapter_pattern: Some("(unclosed".to_string()),
            ..TxtOptions::default()
        };
        assert!(parse("第一章\n本文。", &opts).is_err());
    }
}
