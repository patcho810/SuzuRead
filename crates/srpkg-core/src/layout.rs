//! Author-controlled layout and annotations. Computed pages never enter the package.

use serde::{Deserialize, Serialize};

/// Author layout intent. Older packages may also carry `mode`, `lines` and
/// `vertical_position` (removed in 2.2): serde ignores them, so they still open.
///
/// Lengths are relative (`em` = characters, `scale` = multiple of the reader's
/// font size) so the reader's own typography stays in charge of absolute sizes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockLayout {
    pub page_break_before: bool,
    pub page_break_after: bool,
    pub align: TextAlign,
    pub heading_level: Option<u8>,
    /// Whole-block indent from the start edge, in em (字下げ / quotations). 0..=20.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_indent: Option<f32>,
    /// First-line indent in em; negative with `start_indent` gives a hanging indent. -20..=20.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_indent: Option<f32>,
    /// Indent from the end edge, in em (字上げ). 0..=20.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_indent: Option<f32>,
    /// Block font size as a multiple of the body size. 0.5..=3.0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<FontRole>,
    /// Do not wrap lines (poems, text art). Whitespace is always preserved regardless.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_wrap: bool,
}

/// A semantic font role; the reader maps it to its own typefaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontRole {
    Gothic,
    Mincho,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmphasisStyle {
    Sesame,
    Dot,
    Circle,
    DoubleCircle,
    Triangle,
}

/// Inline styling over `[start, end)` UTF-16 offsets of a sentence's text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InlineMark {
    pub start: u32,
    pub end: u32,
    #[serde(flatten)]
    pub kind: MarkKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strike,
    /// 縦中横: no visual effect in horizontal reading, kept for vertical text.
    Tcy,
    Sup,
    Sub,
    /// 傍点 (emphasis marks).
    Emphasis {
        style: EmphasisStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filled: Option<bool>,
    },
    /// Inline font size as a multiple of the surrounding size. 0.5..=3.0.
    Size {
        scale: f32,
    },
    Font {
        role: FontRole,
    },
}

/// Marks of one attribute may not overlap; marks of different attributes may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkAttribute {
    Bold,
    Italic,
    Underline,
    Strike,
    Tcy,
    VerticalPosition,
    Emphasis,
    Size,
    Font,
}

impl MarkKind {
    pub fn attribute(&self) -> MarkAttribute {
        match self {
            Self::Bold => MarkAttribute::Bold,
            Self::Italic => MarkAttribute::Italic,
            Self::Underline => MarkAttribute::Underline,
            Self::Strike => MarkAttribute::Strike,
            Self::Tcy => MarkAttribute::Tcy,
            Self::Sup | Self::Sub => MarkAttribute::VerticalPosition,
            Self::Emphasis { .. } => MarkAttribute::Emphasis,
            Self::Size { .. } => MarkAttribute::Size,
            Self::Font { .. } => MarkAttribute::Font,
        }
    }
}

/// An inline image (外字 / icon) displayed in place of `text[start..end]`.
/// The covered text is its stand-in for copying, search, export and AI input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InlineImage {
    pub start: u32,
    pub end: u32,
    /// Package-relative path under `assets/`.
    pub src: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    /// Intrinsic size; only the aspect ratio is used when rendering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WritingMode {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageProgression {
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextRange {
    pub sentence_id: String,
    /// UTF-16 offsets into the sentence's original text; end is exclusive.
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubyAnnotation {
    pub id: String,
    pub start: u32,
    pub end: u32,
    /// Authored display text, independent of a dictionary's pronunciation.
    pub text: String,
    #[serde(default)]
    pub style: RubyStyle,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RubyStyle {
    #[default]
    Above,
    Parentheses,
}
