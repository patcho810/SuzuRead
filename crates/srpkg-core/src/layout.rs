//! Author-controlled layout and annotations. Computed pages never enter the package.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockLayout {
    pub mode: LayoutMode,
    pub page_break_before: bool,
    pub page_break_after: bool,
    pub align: TextAlign,
    /// Position in the free vertical space of an isolated page: 0 = top, 1 = bottom.
    pub vertical_position: f64,
    pub heading_level: Option<u8>,
    /// Only composed blocks have authored line positions. Missing lines flow normally.
    pub lines: Vec<LinePosition>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    #[default]
    Flow,
    Composed,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinePosition {
    /// Stable ID of the first sentence on this authored source line.
    pub sentence_id: String,
    /// Baseline-grid row relative to the block, including fractional rows.
    pub row: f64,
    /// Horizontal inset measured in source-text font sizes, not pixels.
    pub inset_em: f64,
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
