//! Validate authored layout without relying on a particular screen size or font.

use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::layout::LayoutMode;
use crate::manifest::{Block, BlockType};

fn invalid(block: &Block, detail: &str) -> Error {
    Error::InvalidPackage(format!("block `{}`: {detail}", block.id))
}

/// UTF-16 boundaries must not split a surrogate pair, even when no tokens exist.
fn valid_range(text: &str, start: u32, end: u32) -> bool {
    if start >= end {
        return false;
    }
    let mut offset = 0u32;
    let mut found_start = start == 0;
    let mut found_end = false;
    for character in text.chars() {
        offset += character.len_utf16() as u32;
        found_start |= offset == start;
        found_end |= offset == end;
        if offset >= end {
            break;
        }
    }
    found_start && found_end
}

fn bounded(value: f64, maximum: f64) -> bool {
    value.is_finite() && (0.0..=maximum).contains(&value)
}

pub(crate) fn check_layout(block: &Block) -> Result<()> {
    if let Some(spacing) = &block.source_spacing {
        if !spacing
            .before
            .chars()
            .chain(spacing.after.chars())
            .all(char::is_whitespace)
        {
            return Err(invalid(block, "source spacing may only contain whitespace"));
        }
    }
    let Some(layout) = &block.layout else {
        return Ok(());
    };
    if !bounded(layout.vertical_position, 1.0) {
        return Err(invalid(block, "vertical_position must be between 0 and 1"));
    }
    if let Some(level) = layout.heading_level {
        if !(1..=6).contains(&level) || block.block_type != BlockType::Heading {
            return Err(invalid(
                block,
                "heading_level requires a heading and must be 1..6",
            ));
        }
    }
    if layout.mode == LayoutMode::Flow && !layout.lines.is_empty() {
        return Err(invalid(
            block,
            "authored line positions require composed layout",
        ));
    }
    let mut seen_lines = HashSet::new();
    let mut previous_row = None;
    let mut previous_index = None;
    for line in &layout.lines {
        let index = block
            .sentences
            .iter()
            .position(|s| s.id == line.sentence_id)
            .ok_or_else(|| invalid(block, "layout line references a missing sentence"))?;
        if index != 0 && !block.sentences[index].line_start {
            return Err(invalid(
                block,
                "layout line must reference the start of a source line",
            ));
        }
        if !seen_lines.insert(&line.sentence_id)
            || previous_index.is_some_and(|previous| index <= previous)
            || previous_row.is_some_and(|previous| line.row < previous)
        {
            return Err(invalid(
                block,
                "layout lines must follow the source reading order",
            ));
        }
        if !bounded(line.row, 1024.0) || !bounded(line.inset_em, 256.0) {
            return Err(invalid(
                block,
                "line row or inset exceeds the supported layout bounds",
            ));
        }
        previous_row = Some(line.row);
        previous_index = Some(index);
    }
    Ok(())
}

pub(crate) fn check_annotations(block: &Block, ids: &mut HashSet<String>) -> Result<()> {
    for sentence in &block.sentences {
        let mut previous_end = 0;
        for ruby in &sentence.ruby {
            if ruby.id.trim().is_empty() || !ids.insert(ruby.id.clone()) {
                return Err(invalid(
                    block,
                    "annotation IDs must be nonempty and unique in a chapter",
                ));
            }
            if ruby.text.trim().is_empty() || ruby.text.chars().count() > 1000 {
                return Err(invalid(
                    block,
                    "special reading must contain 1..1000 characters",
                ));
            }
            if ruby.start < previous_end || !valid_range(&sentence.text, ruby.start, ruby.end) {
                return Err(invalid(
                    block,
                    "special readings overlap or have invalid UTF-16 ranges",
                ));
            }
            previous_end = ruby.end;
        }
    }
    for note in &block.notes {
        if let Some(id) = &note.id {
            if id.trim().is_empty() || !ids.insert(id.clone()) {
                return Err(invalid(
                    block,
                    "annotation IDs must be nonempty and unique in a chapter",
                ));
            }
        } else if !note.ranges.is_empty() {
            return Err(invalid(block, "anchored notes require a stable ID"));
        }
        let mut previous = None;
        for range in &note.ranges {
            let index = block
                .sentences
                .iter()
                .position(|s| s.id == range.sentence_id)
                .ok_or_else(|| invalid(block, "note references a missing sentence"))?;
            if !valid_range(&block.sentences[index].text, range.start, range.end) {
                return Err(invalid(block, "note has an invalid UTF-16 range"));
            }
            if previous.is_some_and(|(last_index, last_end)| {
                index < last_index || (index == last_index && range.start < last_end)
            }) {
                return Err(invalid(
                    block,
                    "note ranges must be ordered and non-overlapping",
                ));
            }
            previous = Some((index, range.end));
        }
    }
    Ok(())
}
