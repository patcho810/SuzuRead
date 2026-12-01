//! `.srpkg` 格式的 serde 结构定义 —— 打包侧与运行时的唯一契约。
//!
//! 对齐粒度为**句（sentence）**级：文本块由句数组构成，每句自带原文、分词、译文。
//! 词典读音由 tokens 承载；作品特殊注音另存 `Sentence.ruby`。token 的 `s` / `e` 是 **UTF-16 code unit**
//! 下标（与 JS String 原生一致），**相对所属句的 `text`**（非段）。
//!
//! spec 2.0：由段级对齐升为句级对齐（破坏性变更）。历史演进见记忆 [[srpkg-block-model]]。

use crate::layout::{
    BlockLayout, InlineImage, InlineMark, PageProgression, RubyAnnotation, TextRange, WritingMode,
};
use serde::{Deserialize, Serialize};

/// 当前支持的格式规范版本。
///
/// 2.2：新增可选块排版、特殊注音和注释范围。
/// 2.3：行内样式 `marks`、行内图片 `inline_images`、块排版缩进/字号/字体/不折行、
/// `separator` 块、书级 `writing_mode` / `page_progression`。新版本仍可读 2.2 数据；
/// 不保证旧版本读新包。
pub const SPEC_VERSION: &str = "2.3";

/// `manifest.json` —— 包元信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub spec_version: String,
    /// 来源标识，仅参考；DB 主键另用自生成的 `library_id`。
    pub manifest_package_id: String,
    pub title: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 封面在包内的相对路径，如 `assets/cover.jpg`。
    #[serde(default)]
    pub cover: Option<String>,
    pub source_lang: String,
    pub target_lang: String,
    #[serde(default)]
    pub features: Features,
    pub chapters: Vec<ChapterMeta>,
    /// 作品扩展元数据；AI 术语表独立保存在应用中，不写入作品包。
    #[serde(default)]
    pub extensions: serde_json::Value,
    /// 原书书写方向，只记录（阅读页始终横排）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing_mode: Option<WritingMode>,
    /// 原书翻页方向，只记录。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_progression: Option<PageProgression>,
}

/// 包能力标记。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Features {
    #[serde(default)]
    pub phonetic: bool,
    #[serde(default)]
    pub fine_translation: bool,
    #[serde(default)]
    pub tokenized: bool,
    #[serde(default)]
    pub audio: bool,
}

/// manifest 中的章节条目（不含正文）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterMeta {
    pub id: String,
    pub title: String,
    /// 章节 JSON 在包内的相对路径，如 `content/ch01.json`。
    pub file: String,
    #[serde(default)]
    pub word_count: Option<u32>,
}

/// 单章正文 —— `content/chNN.json`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub chapter_id: String,
    pub blocks: Vec<Block>,
}

/// 段级内容块 —— 章内内容的顶层单位。
///
/// 文本类块（`paragraph` / `heading` / `note`）带 `sentences`（句数组，句级对齐）；
/// `image` 块带 `image`；`separator` 块两者都没有。由 `validate` 按 `block_type`
/// 保证形状（文本块必有非空 sentences、图片块必有 image、分隔线两者皆无）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    /// 稳定 ID = 跨语言对齐键，章内唯一。
    pub id: String,
    #[serde(rename = "type")]
    pub block_type: BlockType,
    /// 文本类块的句数组；图片块为空。每句自带原文 / 分词 / 译文。
    #[serde(default)]
    pub sentences: Vec<Sentence>,
    /// 图片块的图片载荷；文本类块为 `None`。图注 `caption` 可复用 `translation` 翻译。
    #[serde(default)]
    pub image: Option<ImagePayload>,
    /// 图片块的图注精译（文本块的译文下沉到各句，不用此字段）。
    #[serde(default)]
    pub translation: Option<Translation>,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// 本块之前的**额外**空行数（排版信号，spec 2.1）。
    ///
    /// `0` = 相邻块间的常规段距；`n > 0` = 源文里此块前多空了 `n` 行，渲染时按此
    /// 放大块间留白，还原作者的大停顿。缺省 `0`（老 2.0 包无此字段即视为常规段距）。
    #[serde(default)]
    pub gap_before: u32,
    /// Literal whitespace surrounding an imported text block. Newlines are normalized
    /// to LF; unlike decorative paragraph margins, these characters belong to the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_spacing: Option<SourceSpacing>,
    /// Optional authored layout. Old packages use ordinary flowing paragraphs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<BlockLayout>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SourceSpacing {
    #[serde(default)]
    pub before: String,
    #[serde(default)]
    pub after: String,
}

/// 句级单位 —— 高亮 / 切换 / 双语对齐的基本粒度。
///
/// `tokens` 的 `s` / `e` 偏移相对**本句** `text`（非段）。`translation` 逐句一对一。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sentence {
    /// 句稳定 ID，章内唯一（用于续读定位 / 笔记锚点）。
    pub id: String,
    pub text: String,
    /// 存在则可渲染 ruby；`s` / `e` 为句内 UTF-16 code unit 偏移。
    #[serde(default)]
    pub tokens: Vec<Token>,
    /// 本句精译，与句一对一。
    #[serde(default)]
    pub translation: Option<Translation>,
    /// 本句所在源码行是否有段首缩进（排版信号，spec 2.1）。
    ///
    /// `true` = 叙述行（源文以全角空格等缩进起首），渲染时首行缩进两格；
    /// `false` = 对话 / 顶格行（如 `「…」`），渲染顶格。缺省 `false`
    /// （老 2.0 包无此字段即视为顶格，与升级前渲染一致）。
    #[serde(default)]
    pub indent: bool,
    /// 本句是否为其所在**源码行的起始句**（排版信号，spec 2.1）。
    ///
    /// 源文一行可能含多句（`…だ。…ない。`）。分句仍逐句独立（点句翻译 / 高亮的粒度），
    /// 但渲染时同一源码行的多句应**内联在同一段**、只在源文真正换行处才另起一行：
    /// `true` = 行首句（渲染另起一行）；`false` = 同行续写句（内联接在前句后）。
    /// 缺省 `true`（老 2.0 包无此字段即每句各自成行，与升级前渲染一致）。
    #[serde(default = "default_true")]
    pub line_start: bool,
    /// Special readings are part of the work, not a reader display mode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruby: Vec<RubyAnnotation>,
    /// Inline styling; one value per character per attribute (see `validate_layout`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<InlineMark>,
    /// Inline images shown in place of the text they cover.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline_images: Vec<InlineImage>,
}

/// serde 默认值助手：`line_start` 缺省为 `true`（见字段说明）。
fn default_true() -> bool {
    true
}

/// 图片块载荷。`src` 为包内相对路径（如 `assets/img/p1.jpg`），受 `sanitize_entry_name` 约束。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePayload {
    /// 包内相对路径，指向一份随包资产。
    pub src: String,
    /// 无障碍替代文本。
    #[serde(default)]
    pub alt: Option<String>,
    /// 图注原文；其译文走 `block.translation`。
    #[serde(default)]
    pub caption: Option<String>,
    /// 原始像素宽（用于渲染时预留占位，避免布局跳动）。
    #[serde(default)]
    pub width: Option<u32>,
    /// 原始像素高。
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockType {
    Paragraph,
    Heading,
    Image,
    Note,
    /// A thematic break (`<hr>`): carries neither sentences nor an image.
    Separator,
}

impl BlockType {
    /// Text blocks carry sentences; image and separator blocks never do.
    pub fn is_text(self) -> bool {
        matches!(self, Self::Paragraph | Self::Heading | Self::Note)
    }
}

/// 单个词 token。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    /// UTF-16 code unit 起始下标（含）。
    pub s: u32,
    /// UTF-16 code unit 结束下标（不含）；严格 `s < e`。
    pub e: u32,
    /// 表面形，必须等于 `text` 在 `[s, e)` 上的切片。
    pub surface: String,
    #[serde(default)]
    pub phonetic: Option<String>,
    #[serde(default)]
    pub lemma: Option<String>,
    #[serde(default)]
    pub pos: Option<String>,
}

/// 段级精译。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Translation {
    pub text: String,
    #[serde(default)]
    pub translator: TranslatorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslatorKind {
    #[default]
    Human,
    Mt,
    Ai,
}

/// 译者注 / 术语注。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub text: String,
    #[serde(default)]
    pub anchor: Option<String>,
    /// A note may cover multiple sentences in its owning block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<TextRange>,
}
