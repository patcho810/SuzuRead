//! TXT carries text and paragraph breaks, not reliable semantic structure.
//! Preserve authored whitespace and separators. Chapter detection is explicitly opt-in.

use regex::Regex;

use super::{RawChapter, RawLine, RawParagraph};
use crate::error::{Error, Result};
use crate::manifest::{BlockType, SourceSpacing};

/// Available to callers offering explicit chapter recognition; never applied by default.
pub const DEFAULT_CHAPTER_PATTERN: &str = r"^\s*(第\s*[0-9一二三四五六七八九十百千零两]+\s*[章节節回卷話话篇部]|序章|序|楔子|卷\s*[0-9一二三四五六七八九十]+|Chapter\s+[0-9IVXLCDM]+|CHAPTER\s+[0-9IVXLCDM]+)(\s|:|：|、|\.|$)";

#[derive(Debug, Clone)]
pub struct TxtOptions {
    /// None imports everything into a single body chapter.
    pub chapter_pattern: Option<String>,
    pub preface_title: String,
    pub single_chapter_title: String,
}

impl Default for TxtOptions {
    fn default() -> Self {
        Self {
            chapter_pattern: None,
            preface_title: "前言".into(),
            single_chapter_title: "正文".into(),
        }
    }
}

fn finish_paragraph(
    lines: &mut Vec<RawLine>,
    paragraphs: &mut Vec<RawParagraph>,
    gap: u32,
    before: &mut String,
) {
    if !lines.is_empty() {
        paragraphs.push(RawParagraph {
            block_type: BlockType::Paragraph,
            lines: std::mem::take(lines),
            gap_before: gap,
            source_spacing: Some(SourceSpacing {
                before: std::mem::take(before),
                after: String::new(),
            }),
        });
    }
}

fn finish_chapter(title: &str, paragraphs: &mut Vec<RawParagraph>, chapters: &mut Vec<RawChapter>) {
    if !paragraphs.is_empty() {
        chapters.push(RawChapter {
            title: title.to_owned(),
            paragraphs: std::mem::take(paragraphs),
        });
    }
}

pub fn parse(text: &str, options: &TxtOptions) -> Result<Vec<RawChapter>> {
    let heading = options
        .chapter_pattern
        .as_deref()
        .map(Regex::new)
        .transpose()
        .map_err(|error| Error::Convert(format!("invalid chapter pattern: {error}")))?;
    let normalized = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut title = if heading.is_some() {
        options.preface_title.clone()
    } else {
        options.single_chapter_title.clone()
    };
    let mut chapters = Vec::new();
    let mut paragraphs = Vec::new();
    let mut lines = Vec::new();
    let mut pending_whitespace = String::new();
    let mut paragraph_before = String::new();
    let mut paragraph_gap = 0;

    for segment in normalized.split_inclusive('\n') {
        let line = segment.strip_suffix('\n').unwrap_or(segment);
        if heading
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(line))
        {
            finish_paragraph(
                &mut lines,
                &mut paragraphs,
                paragraph_gap,
                &mut paragraph_before,
            );
            finish_chapter(&title, &mut paragraphs, &mut chapters);
            title = line.trim().to_owned();
            pending_whitespace.clear();
            paragraph_gap = 0;
        } else if line.trim().is_empty() {
            finish_paragraph(
                &mut lines,
                &mut paragraphs,
                paragraph_gap,
                &mut paragraph_before,
            );
            pending_whitespace.push_str(segment);
        } else {
            if lines.is_empty() {
                let newlines = pending_whitespace
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count() as u32;
                paragraph_gap = newlines.saturating_sub(if paragraphs.is_empty() { 0 } else { 2 });
                paragraph_before = std::mem::take(&mut pending_whitespace);
            }
            // Internal line breaks use RawLine boundaries; surrounding whitespace
            // is stored separately so paragraph editing cannot silently discard it.
            lines.push(RawLine::new(line, false));
            pending_whitespace = if segment.ends_with('\n') {
                "\n".into()
            } else {
                String::new()
            };
        }
    }
    finish_paragraph(
        &mut lines,
        &mut paragraphs,
        paragraph_gap,
        &mut paragraph_before,
    );
    if let Some(last) = paragraphs
        .last_mut()
        .and_then(|paragraph| paragraph.source_spacing.as_mut())
    {
        last.after = pending_whitespace;
    }
    finish_chapter(&title, &mut paragraphs, &mut chapters);
    Ok(chapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn body_does_not_guess_headings_or_drop_separators() {
        let chapters = parse(
            "第一章\n　本文。  \n＝＝＝\n【補足】\n\n次の段落",
            &TxtOptions::default(),
        )
        .unwrap();
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0].title, "正文");
        assert_eq!(chapters[0].paragraphs.len(), 2);
        let paragraph = &chapters[0].paragraphs[0];
        assert_eq!(paragraph.block_type, BlockType::Paragraph);
        assert_eq!(
            paragraph
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["第一章", "　本文。  ", "＝＝＝", "【補足】"]
        );
        assert!(paragraph.lines.iter().all(|line| !line.indent));
    }
    #[test]
    fn chapter_detection_is_explicit_and_supports_preface() {
        let options = TxtOptions {
            chapter_pattern: Some(DEFAULT_CHAPTER_PATTERN.into()),
            ..TxtOptions::default()
        };
        let chapters = parse("前言内容\n\n第一章\n本文\nChapter 2\nHello", &options).unwrap();
        assert_eq!(
            chapters
                .iter()
                .map(|c| c.title.as_str())
                .collect::<Vec<_>>(),
            vec!["前言", "第一章", "Chapter 2"]
        );
    }
    #[test]
    fn bom_and_newlines_are_normalized() {
        let chapters = parse("\u{feff}one\r\ntwo\rthree\n\nfour", &TxtOptions::default()).unwrap();
        assert_eq!(
            chapters[0].paragraphs[0]
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["one", "two", "three"]
        );
        assert_eq!(chapters[0].paragraphs.len(), 2);
    }
    #[test]
    fn extra_blank_lines_are_retained_as_spacing() {
        let chapters = parse("\n\nfirst\n\nsecond\n\n\n\nthird", &TxtOptions::default()).unwrap();
        assert_eq!(
            chapters[0]
                .paragraphs
                .iter()
                .map(|p| p.gap_before)
                .collect::<Vec<_>>(),
            vec![2, 0, 2]
        );
    }
    #[test]
    fn empty_input_and_invalid_patterns() {
        assert!(parse("   \n\n", &TxtOptions::default()).unwrap().is_empty());
        let options = TxtOptions {
            chapter_pattern: Some("(".into()),
            ..TxtOptions::default()
        };
        assert!(parse("body", &options).is_err());
    }
}
