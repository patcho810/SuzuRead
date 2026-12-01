//! Every place a package refers to an asset: the cover, image blocks and inline images.
//! Import, path normalization, export, backup and the CLI all go through here so a new
//! kind of reference cannot be forgotten by one of them.

use std::collections::BTreeSet;

use crate::manifest::{Chapter, Manifest};

/// Asset paths referenced by one chapter.
pub fn chapter_refs(chapter: &Chapter) -> impl Iterator<Item = &String> {
    chapter.blocks.iter().flat_map(|block| {
        block.image.iter().map(|image| &image.src).chain(
            block
                .sentences
                .iter()
                .flat_map(|sentence| sentence.inline_images.iter().map(|image| &image.src)),
        )
    })
}

/// Mutable access to every asset path in one chapter, for rewriting.
pub fn chapter_refs_mut(chapter: &mut Chapter) -> impl Iterator<Item = &mut String> {
    chapter.blocks.iter_mut().flat_map(|block| {
        block.image.iter_mut().map(|image| &mut image.src).chain(
            block.sentences.iter_mut().flat_map(|sentence| {
                sentence
                    .inline_images
                    .iter_mut()
                    .map(|image| &mut image.src)
            }),
        )
    })
}

/// All distinct asset paths of a package, in stable order.
pub fn asset_refs<'a>(
    manifest: &Manifest,
    chapters: impl IntoIterator<Item = &'a Chapter>,
) -> BTreeSet<String> {
    let mut refs: BTreeSet<String> = manifest.cover.iter().cloned().collect();
    for chapter in chapters {
        refs.extend(chapter_refs(chapter).cloned());
    }
    refs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::InlineImage;
    use crate::manifest::{Block, BlockType, ImagePayload, Sentence};

    fn chapter() -> Chapter {
        let sentence = Sentence {
            id: "s1".into(),
            text: "〓".into(),
            tokens: vec![],
            translation: None,
            indent: false,
            line_start: true,
            ruby: vec![],
            marks: vec![],
            inline_images: vec![InlineImage {
                start: 0,
                end: 1,
                src: "assets/gaiji.png".into(),
                alt: None,
                width: None,
                height: None,
            }],
        };
        let text = Block {
            id: "b1".into(),
            block_type: BlockType::Paragraph,
            sentences: vec![sentence],
            image: None,
            translation: None,
            notes: vec![],
            gap_before: 0,
            source_spacing: None,
            layout: None,
        };
        let image = Block {
            id: "b2".into(),
            block_type: BlockType::Image,
            sentences: vec![],
            image: Some(ImagePayload {
                src: "assets/plate.jpg".into(),
                alt: None,
                caption: None,
                width: None,
                height: None,
            }),
            ..text.clone()
        };
        Chapter {
            chapter_id: "ch1".into(),
            blocks: vec![text, image],
        }
    }

    #[test]
    fn collects_block_and_inline_images() {
        let refs: Vec<_> = chapter_refs(&chapter()).cloned().collect();
        assert_eq!(refs, vec!["assets/gaiji.png", "assets/plate.jpg"]);
    }

    #[test]
    fn rewrites_every_reference() {
        let mut chapter = chapter();
        for src in chapter_refs_mut(&mut chapter) {
            *src = src.replace("assets/", "assets/x-");
        }
        let refs: Vec<_> = chapter_refs(&chapter).cloned().collect();
        assert_eq!(refs, vec!["assets/x-gaiji.png", "assets/x-plate.jpg"]);
    }
}
