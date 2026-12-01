//! `.srpkg` 内容校验 —— 导入入库前的完整检查。
//!
//! `.srpkg` 是不可信输入：[`SafeZipReader`] 已挡住 zip 层面的攻击（路径逃逸 /
//! zip bomb），本模块负责**内容层面**的规范一致性，尤其是 token 的
//! UTF-16 偏移边界（错误的 `s`/`e` 会让前端渲染 ruby 时切进 surrogate pair）。
//!
//! 校验项（见项目 log「Zip 安全 · 校验时机」）：
//! - `spec_version` 兼容。
//! - manifest 引用的章节文件都存在。
//! - `block.id` 全局唯一（跨章）；`sentence.id` 章内唯一。
//! - 块形状：文本块必有非空 `sentences`、图片块必有 `image`，二者互斥。
//! - 每个 token（偏移相对**所在句** `text`）：`0 <= s < e <= text.utf16_len()`
//!   （严格 `s < e`，拒空 token）；`s`/`e` 落在 `char` 边界对应的 UTF-16 下标上
//!   （不切 surrogate pair）；`text[s..e]`（UTF-16 切片）== `surface`。
//! - 同句内 tokens 按 `s` 升序、互不交叠（`tokens[i].e <= tokens[i+1].s`）。
//!
//! [`SafeZipReader`]: crate::reader::SafeZipReader

use crate::error::{Error, Result};
use crate::manifest::{Block, BlockType, Chapter, Manifest, SPEC_VERSION};
use crate::reader::{sanitize_entry_name, SafeZipReader};

/// 判断给定 `spec_version` 是否被当前实现支持。
///
/// 采用 major 版本兼容策略：major 相同即兼容（minor 向后兼容新增字段）。
pub fn is_spec_supported(version: &str) -> bool {
    fn major(v: &str) -> Option<&str> {
        v.split('.').next().filter(|s| !s.is_empty())
    }
    match (major(version), major(SPEC_VERSION)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// 对整个包做完整校验：读取所有章节并逐 block / token 检查。
///
/// 会通过 `reader` 实际读取每个章节文件（受 reader 的大小预算约束），
/// 因此天然覆盖「manifest 引用的章节文件是否存在」。
pub fn full_check(reader: &mut SafeZipReader) -> Result<()> {
    // clone 出 manifest，避免与后续 `reader` 可变借用冲突。
    let manifest = reader.manifest().clone();
    check_manifest(&manifest)?;

    let mut seen_block_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut referenced: std::collections::BTreeSet<String> =
        manifest.cover.iter().cloned().collect();

    for chapter_meta in &manifest.chapters {
        let raw = reader.read_chapter_raw(&chapter_meta.file)?;
        let chapter: Chapter = serde_json::from_slice(&raw)?;

        if chapter.chapter_id != chapter_meta.id {
            return Err(Error::InvalidPackage(format!(
                "chapter file `{}` has chapter_id `{}`, expected `{}`",
                chapter_meta.file, chapter.chapter_id, chapter_meta.id
            )));
        }

        check_chapter(&chapter, &mut seen_block_ids)?;
        referenced.extend(crate::assets::chapter_refs(&chapter).cloned());
    }

    for asset in &referenced {
        sanitize_entry_name(asset)?;
        if !reader.contains(asset) {
            return Err(Error::InvalidPackage(format!(
                "referenced asset `{asset}` is missing from the package"
            )));
        }
    }

    Ok(())
}

/// 校验 manifest 自身（不触及章节内容）。
pub fn check_manifest(manifest: &Manifest) -> Result<()> {
    if !is_spec_supported(&manifest.spec_version) {
        return Err(Error::InvalidPackage(format!(
            "unsupported spec_version `{}` (this build supports `{}`)",
            manifest.spec_version, SPEC_VERSION
        )));
    }
    if manifest.title.trim().is_empty() {
        return Err(Error::InvalidPackage("manifest title is empty".into()));
    }
    if manifest.chapters.is_empty() {
        return Err(Error::InvalidPackage("manifest has no chapters".into()));
    }

    // 章节 id 唯一。
    let mut seen = std::collections::HashSet::new();
    for ch in &manifest.chapters {
        if ch.id.trim().is_empty() {
            return Err(Error::InvalidPackage("chapter has empty id".into()));
        }
        if !seen.insert(ch.id.as_str()) {
            return Err(Error::InvalidPackage(format!(
                "duplicate chapter id `{}`",
                ch.id
            )));
        }
    }

    Ok(())
}

/// 校验单章：block id 唯一（跨章累计到 `seen_block_ids`），句 id 章内唯一，逐句检查 tokens。
pub fn check_chapter(
    chapter: &Chapter,
    seen_block_ids: &mut std::collections::HashSet<String>,
) -> Result<()> {
    // 句 id 章内唯一（续读定位 / 笔记锚点依赖它）。
    let mut seen_sentence_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut annotation_ids = std::collections::HashSet::new();

    for block in &chapter.blocks {
        if block.id.trim().is_empty() {
            return Err(Error::InvalidPackage(format!(
                "block with empty id in chapter `{}`",
                chapter.chapter_id
            )));
        }
        if !seen_block_ids.insert(block.id.clone()) {
            return Err(Error::InvalidPackage(format!(
                "duplicate block id `{}`",
                block.id
            )));
        }
        check_block_shape(block)?;
        crate::validate_layout::check_layout(block)?;
        crate::validate_layout::check_annotations(block, &mut annotation_ids)?;
        crate::validate_layout::check_inline(block)?;

        for (i, sentence) in block.sentences.iter().enumerate() {
            let sctx = || format!("block `{}` sentence[{}]", block.id, i);
            if sentence.id.trim().is_empty() {
                return Err(Error::InvalidPackage(format!(
                    "{}: empty sentence id",
                    sctx()
                )));
            }
            if !seen_sentence_ids.insert(sentence.id.as_str()) {
                return Err(Error::InvalidPackage(format!(
                    "duplicate sentence id `{}` in chapter `{}`",
                    sentence.id, chapter.chapter_id
                )));
            }
            check_sentence_tokens(&block.id, sentence)?;
        }
    }
    Ok(())
}

/// 按 `block_type` 校验载荷形状：文本类块必有非空 `sentences`、图片块必有 `image`，且互斥。
///
/// `sentences`/`image` 都是可选字段，非法组合（图片块带句、文本块无句、两者皆有等）
/// 无法在类型层排除，故在此运行时挡住。图片 `src` 走 `sanitize_entry_name`。
pub fn check_block_shape(block: &Block) -> Result<()> {
    let ctx = || format!("block `{}`", block.id);
    match block.block_type {
        BlockType::Paragraph | BlockType::Heading | BlockType::Note => {
            if block.sentences.is_empty() {
                return Err(Error::InvalidPackage(format!(
                    "{}: text block of type `{:?}` must have at least one sentence",
                    ctx(),
                    block.block_type
                )));
            }
            if block.image.is_some() {
                return Err(Error::InvalidPackage(format!(
                    "{}: text block must not carry `image`",
                    ctx()
                )));
            }
        }
        BlockType::Image => {
            let img = block.image.as_ref().ok_or_else(|| {
                Error::InvalidPackage(format!("{}: image block must have `image`", ctx()))
            })?;
            if !block.sentences.is_empty() {
                return Err(Error::InvalidPackage(format!(
                    "{}: image block must not carry `sentences`",
                    ctx()
                )));
            }
            // src 必须是合法的包内相对路径（拒绝路径逃逸 / 盘符等）。
            sanitize_entry_name(&img.src).map_err(|_| {
                Error::InvalidPackage(format!(
                    "{}: image src `{}` is not a safe path",
                    ctx(),
                    img.src
                ))
            })?;
        }
        BlockType::Separator => {
            if !block.sentences.is_empty() || block.image.is_some() || block.translation.is_some() {
                return Err(Error::InvalidPackage(format!(
                    "{}: separator block must not carry sentences, image or translation",
                    ctx()
                )));
            }
        }
    }
    Ok(())
}

/// 校验单句的 tokens：UTF-16 边界、surface 一致、升序不交叠。偏移相对**本句** `text`。
pub fn check_sentence_tokens(block_id: &str, sentence: &crate::manifest::Sentence) -> Result<()> {
    let tokens = &sentence.tokens;
    if tokens.is_empty() {
        return Ok(());
    }

    let text = &sentence.text;
    // 句原文的 UTF-16 编码，一次性生成，供切片比对。
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let utf16_len = utf16.len() as u32;

    // 合法的 UTF-16 边界下标集合：每个 char 起点 + 末尾。切进 surrogate pair 的
    // 下标不在此集合内。用布尔数组表示 [0, utf16_len] 上哪些下标是边界。
    let mut is_boundary = vec![false; utf16.len() + 1];
    is_boundary[0] = true;
    let mut idx = 0usize;
    for ch in text.chars() {
        idx += ch.len_utf16();
        is_boundary[idx] = true;
    }

    let mut prev_end: u32 = 0;
    for (i, tok) in tokens.iter().enumerate() {
        let ctx = || {
            format!(
                "block `{}` sentence `{}` token[{}]",
                block_id, sentence.id, i
            )
        };

        // 严格 s < e，拒空 token。
        if tok.s >= tok.e {
            return Err(Error::InvalidPackage(format!(
                "{}: empty or inverted range s={} e={}",
                ctx(),
                tok.s,
                tok.e
            )));
        }
        // 上界。
        if tok.e > utf16_len {
            return Err(Error::InvalidPackage(format!(
                "{}: end {} exceeds text utf16 length {}",
                ctx(),
                tok.e,
                utf16_len
            )));
        }
        // 升序、不交叠。
        if tok.s < prev_end {
            return Err(Error::InvalidPackage(format!(
                "{}: overlaps previous token (s={} < prev_end={})",
                ctx(),
                tok.s,
                prev_end
            )));
        }
        // char 边界（不切 surrogate pair）。
        if !is_boundary[tok.s as usize] {
            return Err(Error::InvalidPackage(format!(
                "{}: start {} is not a char boundary (splits a surrogate pair)",
                ctx(),
                tok.s
            )));
        }
        if !is_boundary[tok.e as usize] {
            return Err(Error::InvalidPackage(format!(
                "{}: end {} is not a char boundary (splits a surrogate pair)",
                ctx(),
                tok.e
            )));
        }
        // surface 一致：UTF-16 切片还原成 String 后逐字节比对。
        let slice = &utf16[tok.s as usize..tok.e as usize];
        let surface = String::from_utf16(slice)
            .map_err(|_| Error::InvalidPackage(format!("{}: slice is not valid utf-16", ctx())))?;
        if surface != tok.surface {
            return Err(Error::InvalidPackage(format!(
                "{}: surface `{}` does not match text slice `{}`",
                ctx(),
                tok.surface,
                surface
            )));
        }

        prev_end = tok.e;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{BlockType, ImagePayload, Sentence, Token};

    fn image_block(src: &str) -> Block {
        Block {
            id: "img1".into(),
            block_type: BlockType::Image,
            sentences: vec![],
            image: Some(ImagePayload {
                src: src.into(),
                alt: None,
                caption: None,
                width: None,
                height: None,
            }),
            translation: None,
            notes: vec![],
            gap_before: 0,
            source_spacing: None,
            layout: None,
        }
    }

    /// 单句文本段，句 id 固定 `s1`。
    fn block_with(text: &str, tokens: Vec<Token>) -> Block {
        Block {
            id: "b1".into(),
            block_type: BlockType::Paragraph,
            sentences: vec![sentence("s1", text, tokens)],
            image: None,
            translation: None,
            notes: vec![],
            gap_before: 0,
            source_spacing: None,
            layout: None,
        }
    }

    fn sentence(id: &str, text: &str, tokens: Vec<Token>) -> Sentence {
        Sentence {
            id: id.into(),
            text: text.into(),
            tokens,
            translation: None,
            indent: false,
            line_start: true,
            ruby: vec![],
            marks: vec![],
            inline_images: vec![],
        }
    }

    fn tok(s: u32, e: u32, surface: &str) -> Token {
        Token {
            s,
            e,
            surface: surface.into(),
            phonetic: None,
            lemma: None,
            pos: None,
        }
    }

    /// 用一句直接测 token 校验（偏移相对句 text）。
    fn check_one(text: &str, tokens: Vec<Token>) -> Result<()> {
        check_sentence_tokens("b1", &sentence("s1", text, tokens))
    }

    #[test]
    fn accepts_valid_ascii_tokens() {
        assert!(check_one("hello world", vec![tok(0, 5, "hello"), tok(6, 11, "world")]).is_ok());
    }

    #[test]
    fn accepts_valid_cjk_tokens() {
        // 「今日は晴れ」— 每个字符都在 BMP，1 个 UTF-16 unit。
        assert!(check_one("今日は晴れ", vec![tok(0, 2, "今日"), tok(3, 5, "晴れ")]).is_ok());
    }

    #[test]
    fn rejects_empty_range() {
        assert!(check_one("abc", vec![tok(1, 1, "")]).is_err());
    }

    #[test]
    fn rejects_out_of_bounds() {
        assert!(check_one("abc", vec![tok(0, 5, "abc")]).is_err());
    }

    #[test]
    fn rejects_surface_mismatch() {
        assert!(check_one("hello", vec![tok(0, 5, "HELLO")]).is_err());
    }

    #[test]
    fn rejects_overlap() {
        assert!(check_one("hello", vec![tok(0, 3, "hel"), tok(2, 5, "llo")]).is_err());
    }

    #[test]
    fn rejects_splitting_surrogate_pair() {
        // 😀 = U+1F600，UTF-16 是一个 surrogate pair（2 个 code unit）。
        // 下标 1 落在 pair 中间，不是合法边界。
        let text = "😀";
        assert_eq!(text.encode_utf16().count(), 2);
        assert!(check_one(text, vec![tok(0, 1, "?")]).is_err());
    }

    #[test]
    fn accepts_emoji_as_whole_token() {
        assert!(check_one("😀", vec![tok(0, 2, "😀")]).is_ok());
    }

    #[test]
    fn spec_compat() {
        assert!(is_spec_supported("2.0"));
        assert!(is_spec_supported("2.3"));
        assert!(!is_spec_supported("1.0"));
        assert!(!is_spec_supported(""));
    }

    #[test]
    fn accepts_valid_text_block_shape() {
        let b = block_with("hello", vec![tok(0, 5, "hello")]);
        assert!(check_block_shape(&b).is_ok());
    }

    #[test]
    fn accepts_valid_image_block_shape() {
        assert!(check_block_shape(&image_block("assets/img/p1.jpg")).is_ok());
    }

    #[test]
    fn rejects_text_block_without_sentences() {
        let mut b = block_with("x", vec![]);
        b.sentences = vec![];
        assert!(check_block_shape(&b).is_err());
    }

    #[test]
    fn rejects_text_block_carrying_image() {
        let mut b = block_with("x", vec![]);
        b.image = Some(ImagePayload {
            src: "assets/x.jpg".into(),
            alt: None,
            caption: None,
            width: None,
            height: None,
        });
        assert!(check_block_shape(&b).is_err());
    }

    #[test]
    fn rejects_image_block_without_image() {
        let mut b = image_block("assets/x.jpg");
        b.image = None;
        assert!(check_block_shape(&b).is_err());
    }

    #[test]
    fn rejects_image_block_carrying_sentences() {
        let mut b = image_block("assets/x.jpg");
        b.sentences = vec![sentence("s1", "x", vec![])];
        assert!(check_block_shape(&b).is_err());
    }

    #[test]
    fn rejects_image_src_path_escape() {
        assert!(check_block_shape(&image_block("../../etc/passwd")).is_err());
    }

    // ---- spec 2.3: separator, marks, inline images, layout ranges ----

    use crate::layout::RubyAnnotation;
    use crate::layout::{BlockLayout, EmphasisStyle, InlineImage, InlineMark, MarkKind};

    fn separator() -> Block {
        let mut b = image_block("assets/x.jpg");
        b.id = "sep".into();
        b.block_type = BlockType::Separator;
        b.image = None;
        b
    }

    fn mark(start: u32, end: u32, kind: MarkKind) -> InlineMark {
        InlineMark { start, end, kind }
    }

    fn picture(start: u32, end: u32, src: &str) -> InlineImage {
        InlineImage {
            start,
            end,
            src: src.into(),
            alt: None,
            width: None,
            height: None,
        }
    }

    fn check(block: &Block) -> Result<()> {
        let chapter = Chapter {
            chapter_id: "ch1".into(),
            blocks: vec![block.clone()],
        };
        check_chapter(&chapter, &mut std::collections::HashSet::new())
    }

    fn styled(text: &str, marks: Vec<InlineMark>, images: Vec<InlineImage>) -> Block {
        let mut b = block_with(text, vec![]);
        b.sentences[0].marks = marks;
        b.sentences[0].inline_images = images;
        b
    }

    #[test]
    fn separator_shape() {
        assert!(check(&separator()).is_ok());
        let mut with_text = separator();
        with_text.sentences = vec![sentence("s1", "x", vec![])];
        assert!(check(&with_text).is_err());
        let mut with_image = separator();
        with_image.image = image_block("assets/x.jpg").image;
        assert!(check(&with_image).is_err());
    }

    #[test]
    fn marks_need_valid_utf16_ranges() {
        assert!(check(&styled("abc", vec![mark(0, 3, MarkKind::Bold)], vec![])).is_ok());
        assert!(check(&styled("abc", vec![mark(1, 4, MarkKind::Bold)], vec![])).is_err());
        assert!(check(&styled("abc", vec![mark(2, 2, MarkKind::Bold)], vec![])).is_err());
        // "a\u{1F600}b": offset 2 is inside the surrogate pair.
        let emoji = "a\u{1F600}b";
        assert!(check(&styled(emoji, vec![mark(0, 2, MarkKind::Bold)], vec![])).is_err());
        assert!(check(&styled(emoji, vec![mark(1, 3, MarkKind::Bold)], vec![])).is_ok());
    }

    #[test]
    fn one_value_per_character_per_attribute() {
        let overlap = |a: MarkKind, b: MarkKind| {
            check(&styled(
                "abcdef",
                vec![mark(0, 3, a), mark(2, 5, b)],
                vec![],
            ))
        };
        assert!(overlap(MarkKind::Bold, MarkKind::Bold).is_err());
        assert!(overlap(MarkKind::Sup, MarkKind::Sub).is_err());
        let sesame = MarkKind::Emphasis {
            style: EmphasisStyle::Sesame,
            filled: None,
        };
        let dot = MarkKind::Emphasis {
            style: EmphasisStyle::Dot,
            filled: None,
        };
        assert!(overlap(sesame.clone(), dot).is_err());
        assert!(overlap(MarkKind::Size { scale: 1.5 }, MarkKind::Size { scale: 2.0 }).is_err());
        // Different attributes may stack; touching ranges of one attribute are fine.
        assert!(overlap(MarkKind::Bold, sesame).is_ok());
        let touching = vec![mark(0, 3, MarkKind::Bold), mark(3, 5, MarkKind::Bold)];
        assert!(check(&styled("abcdef", touching, vec![])).is_ok());
    }

    #[test]
    fn mark_values_and_count_are_limited() {
        let size = |scale| {
            check(&styled(
                "ab",
                vec![mark(0, 1, MarkKind::Size { scale })],
                vec![],
            ))
        };
        assert!(size(0.5).is_ok());
        assert!(size(3.5).is_err());
        assert!(size(f32::NAN).is_err());
        let text = "x".repeat(300);
        let many = (0..257).map(|i| mark(i, i + 1, MarkKind::Bold)).collect();
        assert!(check(&styled(&text, many, vec![])).is_err());
    }

    #[test]
    fn inline_images_are_whole_units_under_assets() {
        let gaiji = "a\u{3013}\u{3013}b";
        let ok = styled(gaiji, vec![], vec![picture(1, 3, "assets/g.png")]);
        assert!(check(&ok).is_ok());
        assert!(check(&styled(gaiji, vec![], vec![picture(1, 2, "content/x.png")])).is_err());
        assert!(check(&styled(
            gaiji,
            vec![],
            vec![picture(1, 2, "assets/../x.png")]
        ))
        .is_err());
        let overlapping = vec![picture(0, 2, "assets/a.png"), picture(1, 3, "assets/b.png")];
        assert!(check(&styled("abcd", vec![], overlapping)).is_err());
        // A mark may cover the image whole, but not part of it.
        let whole = vec![mark(0, 3, MarkKind::Bold)];
        assert!(check(&styled(gaiji, whole, vec![picture(1, 3, "assets/g.png")])).is_ok());
        let part = vec![mark(0, 2, MarkKind::Bold)];
        assert!(check(&styled(gaiji, part, vec![picture(1, 3, "assets/g.png")])).is_err());
        let mut ruby = styled(gaiji, vec![], vec![picture(1, 3, "assets/g.png")]);
        ruby.sentences[0].ruby = vec![RubyAnnotation {
            id: "r1".into(),
            start: 2,
            end: 4,
            text: "yomi".into(),
            style: Default::default(),
        }];
        assert!(check(&ruby).is_err());
        ruby.sentences[0].ruby[0].start = 1;
        assert!(check(&ruby).is_ok());
    }

    #[test]
    fn layout_lengths_are_limited() {
        let with = |layout: BlockLayout| {
            let mut b = block_with("x", vec![]);
            b.layout = Some(layout);
            check(&b)
        };
        let hanging = BlockLayout {
            start_indent: Some(1.0),
            text_indent: Some(-1.0),
            ..Default::default()
        };
        assert!(with(hanging).is_ok());
        assert!(with(BlockLayout {
            start_indent: Some(-1.0),
            ..Default::default()
        })
        .is_err());
        assert!(with(BlockLayout {
            scale: Some(4.0),
            ..Default::default()
        })
        .is_err());
        let infinite = BlockLayout {
            end_indent: Some(f32::INFINITY),
            ..Default::default()
        };
        assert!(with(infinite).is_err());
    }

    #[test]
    fn mark_json_shape() {
        let parsed: InlineMark =
            serde_json::from_str(r#"{"start":0,"end":1,"kind":"emphasis","style":"sesame"}"#)
                .unwrap();
        let sesame = MarkKind::Emphasis {
            style: EmphasisStyle::Sesame,
            filled: None,
        };
        assert_eq!(parsed.kind, sesame);
        let written = serde_json::to_value(mark(0, 2, MarkKind::Size { scale: 1.5 })).unwrap();
        assert_eq!(
            written,
            serde_json::json!({"start":0,"end":2,"kind":"size","scale":1.5})
        );
        // Unknown kinds and known kinds with missing payload are errors, not silently dropped.
        let unknown = r#"{"start":0,"end":1,"kind":"glow"}"#;
        assert!(serde_json::from_str::<InlineMark>(unknown).is_err());
        let missing = r#"{"start":0,"end":1,"kind":"size"}"#;
        assert!(serde_json::from_str::<InlineMark>(missing).is_err());
    }

    #[test]
    fn full_check_requires_referenced_assets() {
        use crate::manifest::{ChapterMeta, Features};
        let manifest = Manifest {
            spec_version: SPEC_VERSION.into(),
            manifest_package_id: "t".into(),
            title: "t".into(),
            authors: vec![],
            description: None,
            cover: None,
            source_lang: "ja".into(),
            target_lang: "zh-CN".into(),
            features: Features::default(),
            chapters: vec![ChapterMeta {
                id: "ch1".into(),
                title: "1".into(),
                file: "content/ch1.json".into(),
                word_count: None,
            }],
            extensions: serde_json::Value::Null,
            writing_mode: None,
            page_progression: None,
        };
        let chapter = Chapter {
            chapter_id: "ch1".into(),
            blocks: vec![styled(
                "\u{3013}",
                vec![],
                vec![picture(0, 1, "assets/g.png")],
            )],
        };
        let pack = |with_asset: bool| {
            let mut builder = crate::PackageBuilder::new(&manifest).unwrap();
            builder.add_chapter("content/ch1.json", &chapter).unwrap();
            if with_asset {
                builder.add_asset("assets/g.png", b"png").unwrap();
            }
            let mut reader = SafeZipReader::open(builder.finish().unwrap()).unwrap();
            full_check(&mut reader)
        };
        assert!(pack(true).is_ok());
        assert!(pack(false).is_err());
    }
}
