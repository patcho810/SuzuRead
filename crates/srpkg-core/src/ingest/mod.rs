//! 外部格式 → `.srpkg` 转换（导入 / ingest）。
//!
//! 把 txt / epub 等普通格式解析成 `.srpkg` 的内存表示（manifest + 章节），
//! 交给 [`crate::PackageBuilder`] 落地。放在 srpkg-core 而非 CLI：**App 内的
//! 「导入普通书」也要复用同一套解析**，两边都能调；CLI 只做「读文件 → 调这里 → 写盘」。
//!
//! 各格式产出的句层与源格式路径一致——正文段用 [`crate::split_sentences`] 自动分句，
//! token / 译文留空，待分词器 / AI 后续加工。
//!
//! 格式相关代码（[`txt`]）只负责把输入解析成 [`RawChapter`]（标题 + 原始段落文本），
//! 章节 id / 块 id / 句 id / 文件路径 / manifest 的组装统一由 [`assemble`] 完成，
//! 保证各格式产出的 id 规则一致。当前落地：txt。epub 计划中。

pub mod epub;
pub mod json;
pub mod txt;

use crate::manifest::{
    Block, BlockType, Chapter, ChapterMeta, Features, Manifest, Sentence, SourceSpacing,
    SPEC_VERSION,
};
use crate::segment::split_sentences_preserving_whitespace;

/// 转换时由调用方提供的包元信息（txt 等纯文本无法可靠推断，须外部给定）。
#[derive(Debug, Clone)]
pub struct Metadata {
    pub title: String,
    pub authors: Vec<String>,
    /// 原文语言（BCP-47，如 `ja`）。
    pub source_lang: String,
    /// 译文目标语言（如 `zh-CN`）。
    pub target_lang: String,
    /// 来源标识，写入 `manifest_package_id`（仅参考，非 DB 主键）。
    pub package_id: String,
}

/// 解析出的一个原始源码行：文本 + 是否带段首缩进（排版信号）。
///
/// `indent` 由格式解析器判定（如 txt 里行首的全角空格 `　`）：`true` = 叙述行，
/// `false` = 对话 / 顶格行。分句后传给 [`crate::manifest::Sentence::indent`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawLine {
    pub text: String,
    pub indent: bool,
}

impl RawLine {
    pub fn new(text: impl Into<String>, indent: bool) -> Self {
        Self {
            text: text.into(),
            indent,
        }
    }
}

/// 解析出的一个原始块（段）：类型 + 组成它的**各源码行** + 块前额外留白。
///
/// 保留行边界（而非拼成一整段）是为了忠实还原作者排版：块内每行在 [`assemble`]
/// 里独立分句，行尾即使无终止标点也不与下一行黏连（日式网文常「一行一句」）。
/// `gap_before` = 本块前的额外空行数（0 = 常规段距），透传给 [`crate::manifest::Block::gap_before`]。
/// id 留给 [`assemble`] 分配。
#[derive(Debug, Clone)]
pub struct RawParagraph {
    pub block_type: BlockType,
    pub lines: Vec<RawLine>,
    pub gap_before: u32,
    pub source_spacing: Option<SourceSpacing>,
}

impl RawParagraph {
    /// 常规块（`gap_before = 0`）。带额外留白时直接构造字段。
    pub fn new(block_type: BlockType, lines: Vec<RawLine>) -> Self {
        Self {
            block_type,
            lines,
            gap_before: 0,
            source_spacing: None,
        }
    }
}

/// 解析阶段的一章：标题 + 原始段落序列。格式相关代码只产出这个。
#[derive(Debug, Clone)]
pub struct RawChapter {
    pub title: String,
    pub paragraphs: Vec<RawParagraph>,
}

/// 转换产物：可直接喂给 [`crate::PackageBuilder`] 的 manifest + 章节列表 + 资产。
#[derive(Debug, Clone)]
pub struct ConvertedPackage {
    pub manifest: Manifest,
    /// `(包内相对路径, 章节)`，路径已登记进 `manifest.chapters[].file`。
    pub chapters: Vec<(String, Chapter)>,
    /// 包内路径 → 字节；覆盖 [`crate::assets::asset_refs`] 列出的全部引用。
    pub assets: std::collections::BTreeMap<String, Vec<u8>>,
}

/// 把一个块的**各源码行**自动分句成句层文本块：token / 译文留空。
///
/// 逐行 [`split_sentences`]：块内每行至少产出一句，行尾无终止标点也不与下一行
/// 黏连（保留作者「一行一句」的排版）；行内多句仍按标点细分。全部行分句为空
/// （纯空白块）时返回 `None`，调用方应跳过（校验会拒无句文本块）。
/// 句 id 由 `{block_id}-s{NNN}` 生成，跨行连续编号。
pub(crate) fn text_block(block_id: &str, para: &RawParagraph) -> Option<Block> {
    // 逐行分句：一行可能出多句。缩进标记「段落起始」，故只有每行的**首句**继承该行
    // 缩进，同行后续句为续写（不缩进）。跨行连续编号句 id。
    let mut sentences: Vec<Sentence> = Vec::new();
    for line in &para.lines {
        for (si, text) in split_sentences_preserving_whitespace(&line.text)
            .into_iter()
            .enumerate()
        {
            let seq = sentences.len() + 1;
            sentences.push(Sentence {
                id: format!("{block_id}-s{seq:03}"),
                text,
                tokens: vec![],
                translation: None,
                indent: line.indent && si == 0,
                line_start: si == 0,
                ruby: vec![],
                marks: vec![],
                inline_images: vec![],
            });
        }
    }

    if sentences.is_empty() {
        return None;
    }

    Some(Block {
        id: block_id.to_string(),
        block_type: para.block_type,
        sentences,
        image: None,
        translation: None,
        notes: vec![],
        gap_before: para.gap_before,
        source_spacing: para.source_spacing.clone(),
        layout: None,
    })
}

/// 把解析出的章节列表组装成完整 [`ConvertedPackage`]。
///
/// - 章节 id = `ch{NNN}`，文件 = `content/ch{NNN}.json`（1 起，三位补零）。
/// - 块 id = `{chapter_id}-b{NNN}`；句 id = `{block_id}-s{NNN}`。
/// - `word_count` 按正文字符数估算（CJK 无空格分词，字符数是通用代理）。
/// - 分句后为空的段落被跳过；跳过后整章无块的章节也被丢弃（避免打出空章被校验拒）。
pub fn assemble(meta: &Metadata, raw_chapters: Vec<RawChapter>) -> ConvertedPackage {
    let mut chapter_metas = Vec::new();
    let mut chapters = Vec::new();

    for raw in raw_chapters {
        let seq = chapters.len() + 1;
        let chapter_id = format!("ch{seq:03}");
        let file = format!("content/{chapter_id}.json");

        let mut blocks = Vec::new();
        for para in &raw.paragraphs {
            let block_id = format!("{chapter_id}-b{:03}", blocks.len() + 1);
            if let Some(block) = text_block(&block_id, para) {
                blocks.push(block);
            }
        }

        // 整章无有效块（全是空白段）——丢弃，不登记进 manifest。
        if blocks.is_empty() {
            continue;
        }

        let char_count: usize = blocks
            .iter()
            .flat_map(|b| b.sentences.iter())
            .map(|s| s.text.chars().count())
            .sum();

        chapter_metas.push(ChapterMeta {
            id: chapter_id.clone(),
            title: raw.title,
            file: file.clone(),
            word_count: u32::try_from(char_count).ok(),
        });
        chapters.push((file, Chapter { chapter_id, blocks }));
    }

    let manifest = Manifest {
        spec_version: SPEC_VERSION.to_string(),
        manifest_package_id: meta.package_id.clone(),
        title: meta.title.clone(),
        authors: meta.authors.clone(),
        description: None,
        cover: None,
        source_lang: meta.source_lang.clone(),
        target_lang: meta.target_lang.clone(),
        // 导入的普通书只有原文 + 自动分句：无注音 / 精译 / 分词 / 音频。
        features: Features::default(),
        chapters: chapter_metas,
        extensions: serde_json::Value::Null,
        writing_mode: None,
        page_progression: None,
    };

    ConvertedPackage {
        manifest,
        chapters,
        assets: Default::default(),
    }
}
