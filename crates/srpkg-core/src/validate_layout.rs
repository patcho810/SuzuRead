//! Validate authored layout without relying on a particular screen size or font.

use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::layout::MarkKind;
use crate::limits::{MAX_INLINE_IMAGES_PER_SENTENCE, MAX_MARKS_PER_SENTENCE};
use crate::manifest::{Block, BlockType};
use crate::reader::sanitize_entry_name;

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
    if let Some(level) = layout.heading_level {
        if !(1..=6).contains(&level) || block.block_type != BlockType::Heading {
            return Err(invalid(
                block,
                "heading_level requires a heading and must be 1..6",
            ));
        }
    }
    let lengths = [
        ("start_indent", layout.start_indent, 0.0, 20.0),
        ("text_indent", layout.text_indent, -20.0, 20.0),
        ("end_indent", layout.end_indent, 0.0, 20.0),
        ("scale", layout.scale, 0.5, 3.0),
    ];
    for (name, value, min, max) in lengths {
        if value.is_some_and(|v| !in_range(v, min, max)) {
            return Err(invalid(
                block,
                &format!("{name} must be within {min}..={max}"),
            ));
        }
    }
    Ok(())
}

fn in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

/// Whether `[a, b)` cuts into the image `[c, d)`: an image is one display unit, so a
/// range must either cover it whole or stay outside it.
fn cuts_image(a: u32, b: u32, c: u32, d: u32) -> bool {
    a < d && c < b && !(a <= c && d <= b)
}

/// Marks and inline images: valid UTF-16 ranges, one value per character per mark
/// attribute, images never overlapping each other, and nothing cutting into an image.
pub(crate) fn check_inline(block: &Block) -> Result<()> {
    for sentence in &block.sentences {
        if sentence.marks.len() > MAX_MARKS_PER_SENTENCE
            || sentence.inline_images.len() > MAX_INLINE_IMAGES_PER_SENTENCE
        {
            return Err(invalid(
                block,
                "too many inline marks or images in a sentence",
            ));
        }
        let mut by_attribute: Vec<_> = sentence
            .marks
            .iter()
            .map(|mark| (mark.kind.attribute() as u8, mark.start, mark.end, mark))
            .collect();
        for (_, start, end, mark) in &by_attribute {
            if !valid_range(&sentence.text, *start, *end) {
                return Err(invalid(block, "inline mark has an invalid UTF-16 range"));
            }
            if let MarkKind::Size { scale } = mark.kind {
                if !in_range(scale, 0.5, 3.0) {
                    return Err(invalid(block, "inline size must be within 0.5..=3.0"));
                }
            }
        }
        by_attribute.sort_by_key(|(attribute, start, end, _)| (*attribute, *start, *end));
        for pair in by_attribute.windows(2) {
            if pair[0].0 == pair[1].0 && pair[1].1 < pair[0].2 {
                return Err(invalid(block, "inline marks of one attribute overlap"));
            }
        }

        let mut images: Vec<_> = sentence.inline_images.iter().collect();
        images.sort_by_key(|image| (image.start, image.end));
        for image in &images {
            if !valid_range(&sentence.text, image.start, image.end) {
                return Err(invalid(block, "inline image has an invalid UTF-16 range"));
            }
            if sanitize_entry_name(&image.src).is_err() || !image.src.starts_with("assets/") {
                return Err(invalid(
                    block,
                    "inline image src must be a safe path under assets/",
                ));
            }
            if image
                .alt
                .as_ref()
                .is_some_and(|alt| alt.chars().count() > 1000)
            {
                return Err(invalid(block, "inline image alt text is too long"));
            }
        }
        for pair in images.windows(2) {
            if pair[1].start < pair[0].end {
                return Err(invalid(block, "inline images overlap"));
            }
        }
        for image in &images {
            let (c, d) = (image.start, image.end);
            if sentence
                .ruby
                .iter()
                .any(|r| cuts_image(r.start, r.end, c, d))
                || sentence
                    .marks
                    .iter()
                    .any(|m| cuts_image(m.start, m.end, c, d))
            {
                return Err(invalid(
                    block,
                    "readings and marks must cover an inline image whole or not at all",
                ));
            }
        }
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
