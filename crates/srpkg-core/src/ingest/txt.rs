//! 纯文本（`.txt`）→ [`RawChapter`] 解析。
//!
//! txt 无结构信息，只能靠排版约定还原章节 / 段落。本解析器面向「一行一句」的
//! 日式网文（叙述行以全角空格 `　` 缩进、对话行 `「」` 顶格、空行分组、符号线分场景），
//! 目标是**尽量忠实还原作者排版**，而非把整段揉成连续文本再按标点重切。
//!
//! - **章节**：整行匹配「章节标题正则」的行视为章标题，开启新章。首个标题之前的
//!   内容（若有）归入一个「前言」章。全篇无标题命中时，整篇作为单章。
//! - **块（段）**：章内正文按**空行**分块（一个或多个连续空行为界）；**符号分隔线**
//!   （如 `＝＝＝` / `---` / `＊＊＊`）也作块边界，且其文本被丢弃（`.srpkg` 无分隔线类型）。
//! - **块内保留行边界**：块内每源码行独立成句（行尾无终止标点也不与下一行黏连），
//!   行内多句仍由 [`split_sentences`] 按标点细分。这样对话逐行、叙述紧凑的排版得以保留。
//! - **`【…】` 独占行**：识别为章内 `heading` 块（不开新章——开新章交给章节正则）。
//!
//! 行首全角空格 `　`（U+3000）等缩进会被剥掉（缩进表现交给阅读器 / CSS）。
//! 编码假定为 UTF-8（读文件侧负责，必要时先转码）；开头的 BOM 会被去掉。
//! CRLF / CR 统一按行拆分。
//!
//! [`split_sentences`]: crate::split_sentences

use regex::Regex;

use crate::error::{Error, Result};
use crate::manifest::BlockType;

use super::{RawChapter, RawLine, RawParagraph};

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

    // 累积状态：当前章标题 + 已完成块 + 正在累积的块行。
    let mut chapters: Vec<RawChapter> = Vec::new();
    let mut cur_title: Option<String> = None;
    let mut cur_blocks: Vec<RawParagraph> = Vec::new();
    let mut block_lines: Vec<RawLine> = Vec::new();

    // 「间隔行」计数：块之间的空行 / 分隔线累计。下一个块的 `gap_before` 由它换算——
    // 一个常规段落分隔（单空行）= gap 0；多空行 / 分隔线才产生额外留白。分隔线权重更高
    // （记 2），让场景断裂即使不带环绕空行也能显出比普通段距更大的间隙。收到正文行后清零。
    let mut gap_lines: u32 = 0;

    // 把正在累积的行收成一个 paragraph 块，`gap_before` 取累计的间隔行（减 1 为常规段距）。
    // 收尾后清零 `gap_lines`，因为紧跟块尾的那次分隔属于「常规段距」不额外留白。
    let flush_block =
        |block_lines: &mut Vec<RawLine>, gap_lines: &mut u32, blocks: &mut Vec<RawParagraph>| {
            let lines = std::mem::take(block_lines);
            if !lines.is_empty() {
                blocks.push(RawParagraph {
                    block_type: BlockType::Paragraph,
                    lines,
                    gap_before: gap_lines.saturating_sub(1),
                });
                *gap_lines = 0;
            }
        };

    // 结束当前章，推入 chapters（无内容的章直接丢弃）。
    let flush_chapter = |title: Option<String>,
                         blocks: &mut Vec<RawParagraph>,
                         chapters: &mut Vec<RawChapter>,
                         preface_title: &str| {
        if blocks.is_empty() {
            return;
        }
        chapters.push(RawChapter {
            title: title.unwrap_or_else(|| preface_title.to_string()),
            paragraphs: std::mem::take(blocks),
        });
    };

    for raw_line in normalized.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = trim_indent(line);

        if heading_re.is_match(line) {
            // 命中章标题：先收尾当前块与当前章，再开启新章。跨章不携带 gap。
            flush_block(&mut block_lines, &mut gap_lines, &mut cur_blocks);
            flush_chapter(
                cur_title.take(),
                &mut cur_blocks,
                &mut chapters,
                &options.preface_title,
            );
            gap_lines = 0;
            cur_title = Some(trimmed.to_string());
            continue;
        }

        if trimmed.is_empty() {
            // 空行 = 块边界 + 一个间隔行。
            flush_block(&mut block_lines, &mut gap_lines, &mut cur_blocks);
            gap_lines += 1;
            continue;
        }

        if is_separator_line(trimmed) {
            // 符号分隔线 = 块边界；文本本身丢弃（无分隔线块类型），但计更重的间隔（+2）。
            flush_block(&mut block_lines, &mut gap_lines, &mut cur_blocks);
            gap_lines += 2;
            continue;
        }

        if is_bracket_heading(trimmed) {
            // `【…】` 独占行 → 章内 heading 块（自成一块，不并入前后正文）。
            flush_block(&mut block_lines, &mut gap_lines, &mut cur_blocks);
            cur_blocks.push(RawParagraph {
                block_type: BlockType::Heading,
                lines: vec![RawLine::new(trimmed, false)],
                gap_before: gap_lines.saturating_sub(1),
            });
            gap_lines = 0;
            continue;
        }

        // 正文行：记录是否带段首缩进（裁剪前看行首），再剥掉缩进存文本。
        block_lines.push(RawLine::new(trimmed, has_indent(line)));
    }

    // 收尾最后的块与章。
    flush_block(&mut block_lines, &mut gap_lines, &mut cur_blocks);
    flush_chapter(
        cur_title.take(),
        &mut cur_blocks,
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

/// 剥掉行首行尾的缩进 / 空白，含全角空格 `　`（U+3000）与常见 ASCII 空白。
fn trim_indent(line: &str) -> &str {
    line.trim_matches(|c: char| c == '\u{3000}' || c.is_whitespace())
}

/// 该行是否带段首缩进：行首为全角空格 `　`（U+3000）或普通空白。
///
/// 日式小说叙述行以 `　` 缩进、对话行 `「」` 顶格——据此还原 `Sentence.indent`。
/// 传入的应是**未裁剪**的原行（`trim_indent` 之前）。
fn has_indent(line: &str) -> bool {
    matches!(line.chars().next(), Some(c) if c == '\u{3000}' || c.is_whitespace())
}

/// 是否为「符号分隔线」：整行**仅由分隔符号构成**（长度 ≥ 3）。
///
/// 覆盖 `＝＝＝` / `===` / `---` / `ーーー` / `＊＊＊` / `***` / `___` 及**混合**写法
/// （如 `＝＝＝＝ー`）。允许集合内不同符号混排——作者常在等号线尾接一个长音符；
/// 但整行必须全部落在分隔符集合内，避免误伤含文字的正文。
fn is_separator_line(trimmed: &str) -> bool {
    const SEP_CHARS: &[char] = &[
        '=', '＝', '-', 'ー', '−', '—', '―', '*', '＊', '_', '＿', '~', '～', '·', '・',
    ];
    let mut len = 0usize;
    for c in trimmed.chars() {
        if !SEP_CHARS.contains(&c) {
            return false;
        }
        len += 1;
    }
    // 整行全是分隔符，且总长 ≥ 3（短横线组合不误伤如「—」单破折号）。
    len >= 3
}

/// 是否为 `【…】` 独占标题行：以 `【` 起、`】` 止，中间非空。
fn is_bracket_heading(trimmed: &str) -> bool {
    trimmed.starts_with('【') && trimmed.ends_with('】') && trimmed.chars().count() > 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(chapters: &[RawChapter]) -> Vec<String> {
        chapters.iter().map(|c| c.title.clone()).collect()
    }

    /// 抽出一个块的各行文本，便于与期望字符串数组比对（忽略缩进标志）。
    fn line_texts(para: &RawParagraph) -> Vec<&str> {
        para.lines.iter().map(|l| l.text.as_str()).collect()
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
    fn block_preserves_line_boundaries() {
        // 同一块（空行之间）内的多行各自保留，不拼成一行。
        let text = "第一章\nline one\nline two\n\nnext para";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 2);
        assert_eq!(
            line_texts(&chapters[0].paragraphs[0]),
            vec!["line one", "line two"]
        );
        assert_eq!(line_texts(&chapters[0].paragraphs[1]), vec!["next para"]);
    }

    #[test]
    fn strips_fullwidth_indent() {
        // 行首全角空格 `　`（U+3000）缩进被剥掉。
        let text = "　インデントされた行。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(
            line_texts(&chapters[0].paragraphs[0]),
            vec!["インデントされた行。"]
        );
        // 全角空格缩进 → indent = true。
        assert!(chapters[0].paragraphs[0].lines[0].indent);
    }

    #[test]
    fn separator_line_breaks_block_and_is_dropped() {
        // 符号分隔线作块边界，且其文本不进正文。
        let text = "行一。\n＝＝＝＝＝＝＝\n行二。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 2);
        assert_eq!(line_texts(&chapters[0].paragraphs[0]), vec!["行一。"]);
        assert_eq!(line_texts(&chapters[0].paragraphs[1]), vec!["行二。"]);
        // 分隔符不出现在任何块里。
        let has_sep = chapters
            .iter()
            .flat_map(|c| &c.paragraphs)
            .flat_map(|p| &p.lines)
            .any(|l| l.text.contains('＝'));
        assert!(!has_sep);
    }

    #[test]
    fn mixed_symbol_separator_line_is_dropped() {
        // 混合分隔符（如 `＝…＝ー`）整行仍算分隔线，被丢弃。
        let text = "行一。\n＝＝＝＝ー\n行二。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 2);
        let has_sep = chapters
            .iter()
            .flat_map(|c| &c.paragraphs)
            .flat_map(|p| &p.lines)
            .any(|l| l.text.contains('＝') || l.text.contains('ー'));
        assert!(!has_sep);
    }

    #[test]
    fn bracket_line_becomes_heading_block() {
        // `【…】` 独占行 → 章内 heading 块，不开新章。
        let text = "本文前。\n\n【蛇足】\n\n本文後。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters.len(), 1);
        let headings: Vec<_> = chapters[0]
            .paragraphs
            .iter()
            .filter(|p| p.block_type == BlockType::Heading)
            .collect();
        assert_eq!(headings.len(), 1);
        assert_eq!(line_texts(headings[0]), vec!["【蛇足】"]);
    }

    #[test]
    fn consecutive_dialogue_lines_stay_in_one_block() {
        // 连续对话行（无空行间隔）归入同一块，但每行仍是独立一行（后续独立成句）。
        let text = "「はい」\n「いいえ」\n「そうか」";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 1);
        assert_eq!(
            line_texts(&chapters[0].paragraphs[0]),
            vec!["「はい」", "「いいえ」", "「そうか」"]
        );
        // 对话行顶格 → indent = false。
        assert!(chapters[0].paragraphs[0].lines.iter().all(|l| !l.indent));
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
        assert!(parse("   \n\n  ", &TxtOptions::default())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn invalid_pattern_errors() {
        let opts = TxtOptions {
            chapter_pattern: Some("(unclosed".to_string()),
            ..TxtOptions::default()
        };
        assert!(parse("第一章\n本文。", &opts).is_err());
    }

    #[test]
    fn extra_blank_lines_become_gap_before() {
        // 单空行 = 常规段距（gap 0）；多空行 = 额外留白（gap = 空行数 - 1）。
        let text = "段落一。\n\n段落二。\n\n\n\n段落三。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 3);
        assert_eq!(chapters[0].paragraphs[0].gap_before, 0); // 章首
        assert_eq!(chapters[0].paragraphs[1].gap_before, 0); // 单空行
        assert_eq!(chapters[0].paragraphs[2].gap_before, 2); // 三空行 → 额外 2
    }

    #[test]
    fn separator_line_adds_extra_gap() {
        // 符号分隔线权重更高（+2），场景断裂即使无环绕空行也显更大间隙。
        let text = "行一。\n＝＝＝＝\n行二。";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 2);
        assert_eq!(chapters[0].paragraphs[1].gap_before, 1); // 分隔线 +2 - 1
    }

    #[test]
    fn indent_flag_tracks_line_start() {
        // 全角空格缩进行 → indent true；对话顶格行 → indent false。
        let text = "　叙述行です。\n「対話行です」";
        let chapters = parse(text, &TxtOptions::default()).unwrap();
        assert_eq!(chapters[0].paragraphs.len(), 1);
        let lines = &chapters[0].paragraphs[0].lines;
        assert!(lines[0].indent);
        assert!(!lines[1].indent);
    }
}
