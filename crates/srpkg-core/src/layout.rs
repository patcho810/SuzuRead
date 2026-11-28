//! Author-controlled layout and annotations. Computed pages never enter the package.

use serde::{Deserialize, Serialize};

/// Author layout intent. Older packages may also carry `mode`, `lines` and
/// `vertical_position` (removed in 2.2): serde ignores them, so they still open.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockLayout {
    pub page_break_before: bool,
    pub page_break_after: bool,
    pub align: TextAlign,
    pub heading_level: Option<u8>,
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
