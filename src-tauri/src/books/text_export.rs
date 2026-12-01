//! Text exports preserve readable content; exact page compositions remain in srpkg.
use super::*;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextFormat {
    Txt,
    Markdown,
}

fn escape_markdown(text: &str) -> String {
    let mut output = String::new();
    for character in text.chars() {
        if "\\`*_{}[]()#+-.!|><".contains(character) {
            output.push('\\');
        }
        output.push(character);
    }
    output
}

fn note_anchor<'a>(
    block: &'a srpkg_core::manifest::Block,
    note: &'a srpkg_core::manifest::Note,
) -> Option<(usize, &'a str, u32)> {
    let (sentence, offset) = if let Some(range) = note.ranges.last() {
        (
            block
                .sentences
                .iter()
                .find(|sentence| sentence.id == range.sentence_id)?,
            range.end,
        )
    } else {
        let sentence = note
            .anchor
            .as_ref()
            .and_then(|id| block.sentences.iter().find(|s| &s.id == id))
            .or_else(|| block.sentences.last())?;
        (sentence, sentence.text.encode_utf16().count() as u32)
    };
    Some((
        block.sentences.iter().position(|s| s.id == sentence.id)?,
        &sentence.id,
        offset,
    ))
}

fn append_translation(output: &mut String, text: &str, markdown: bool) {
    if text.is_empty() {
        return;
    }
    if markdown {
        for line in text.lines() {
            output.push_str(&format!("> {}\n", escape_markdown(line)));
        }
    } else {
        output.push_str(text);
        output.push('\n');
    }
    output.push('\n');
}

pub fn chapter_text(chapter: &Chapter, title: &str, format: TextFormat, bilingual: bool) -> String {
    let markdown = matches!(format, TextFormat::Markdown);
    let literal = |text: &str| {
        if markdown {
            escape_markdown(text)
        } else {
            text.to_owned()
        }
    };
    let mut output = if markdown {
        format!("## {}\n\n", literal(title))
    } else {
        format!("{title}\n\n")
    };
    let mut number = 0;
    let mut notes = Vec::new();
    for (block_index, block) in chapter.blocks.iter().enumerate() {
        if let Some(spacing) = &block.source_spacing {
            output.push_str(&spacing.before);
        } else if block_index > 0 {
            output.push_str("\n\n");
        }
        if block.block_type == srpkg_core::manifest::BlockType::Separator {
            output.push_str(if markdown { "---" } else { "* * *" });
            continue;
        }
        let mut markers: HashMap<&str, Vec<(u32, usize)>> = HashMap::new();
        let mut ordered_notes: Vec<_> = block.notes.iter().collect();
        ordered_notes.sort_by_key(|note| {
            note_anchor(block, note)
                .map(|(index, _, offset)| (index, offset))
                .unwrap_or((usize::MAX, u32::MAX))
        });
        for note in ordered_notes {
            number += 1;
            if let Some((_, id, offset)) = note_anchor(block, note) {
                markers.entry(id).or_default().push((offset, number));
            }
            notes.push((number, note.text.as_str()));
        }
        if let Some(image) = &block.image {
            output.push_str(&format!(
                "[{}]\n\n",
                literal(image.alt.as_deref().unwrap_or("插图"))
            ));
            if let Some(caption) = &image.caption {
                output.push_str(&format!("{}\n\n", literal(caption)));
            }
            if bilingual {
                if let Some(translation) = &block.translation {
                    append_translation(&mut output, &translation.text, markdown);
                }
            }
            continue;
        }
        if markdown && block.block_type == srpkg_core::manifest::BlockType::Heading {
            output.push_str(
                &"#".repeat(
                    block
                        .layout
                        .as_ref()
                        .and_then(|layout| layout.heading_level)
                        .unwrap_or(3) as usize,
                ),
            );
            output.push(' ');
        }
        let mut translation = String::new();
        for (index, sentence) in block.sentences.iter().enumerate() {
            if index > 0 && sentence.line_start {
                output.push_str(if markdown { "  \n" } else { "\n" });
            }
            let mut offset = 0u32;
            for character in sentence.text.chars() {
                output.push_str(&literal(&character.to_string()));
                offset += character.len_utf16() as u32;
                for ruby in sentence.ruby.iter().filter(|ruby| ruby.end == offset) {
                    output.push_str(&format!("（{}）", literal(&ruby.text)));
                }
                for (_, number) in markers
                    .get(sentence.id.as_str())
                    .into_iter()
                    .flatten()
                    .filter(|(end, _)| *end == offset)
                {
                    output.push_str(&format!("〔{number}〕"));
                }
            }
            if let Some(text) = &sentence.translation {
                if !translation.is_empty() && sentence.line_start {
                    translation.push('\n');
                }
                translation.push_str(&text.text);
            }
        }
        if let Some(spacing) = &block.source_spacing {
            output.push_str(&spacing.after);
        }
        if bilingual && !translation.is_empty() {
            output.push_str("\n\n");
            append_translation(&mut output, &translation, markdown);
        }
    }
    if !notes.is_empty() {
        output.push_str("\n\n");
        output.push_str(if markdown {
            "### 注释\n\n"
        } else {
            "注释\n\n"
        });
        for (number, text) in notes {
            output.push_str(&format!("〔{number}〕 {}\n\n", literal(text)));
        }
    }
    output
}

impl BookStore {
    pub async fn text_export(
        &self,
        id: &str,
        format: TextFormat,
        bilingual: bool,
    ) -> Result<String> {
        let manifest = self.manifest(id).await?;
        let mut text = match format {
            TextFormat::Markdown => format!("# {}\n\n", escape_markdown(&manifest.title)),
            TextFormat::Txt => format!("{}\n\n", manifest.title),
        };
        for meta in &manifest.chapters {
            text.push_str(&chapter_text(
                &self.chapter(id, &meta.file).await?,
                &meta.title,
                format,
                bilingual,
            ));
            text.push_str("\n\n");
        }
        Ok(text)
    }
}
