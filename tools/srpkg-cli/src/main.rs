//! srpkg-cli —— 最简 `.srpkg` 打包工具。
//!
//! 用法：
//! ```text
//! srpkg pack <input_dir> -o <output.srpkg>
//! ```
//!
//! `<input_dir>` 内需含 `manifest.json`，以及它引用的章节文件（`content/*.json`）
//! 与可选封面。打包完成后会立即用 [`SafeZipReader`] + `validate::full_check`
//! 自检产出的包，确保它真的可被运行时加载。
//!
//! W2: 落地 `pack`。参数打磨（`--validate` / `--from-json` / 更友好的错误）在 W6。
//!
//! [`SafeZipReader`]: srpkg_core::SafeZipReader

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context};
use serde::Deserialize;
use srpkg_core::ingest::{self, txt, Metadata};
use srpkg_core::manifest::{Block, BlockType, Chapter, Sentence};
use srpkg_core::manifest::Manifest;
use srpkg_core::segment::split_sentences;
use srpkg_core::{validate, PackageBuilder, SafeZipReader};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> anyhow::Result<()> {
    match args.first().map(String::as_str) {
        Some("pack") => cmd_pack(&args[1..]),
        Some("convert") => cmd_convert(&args[1..]),
        Some("--version") | Some("-V") => {
            println!("srpkg {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help") | Some("-h") | None => {
            print_usage();
            Ok(())
        }
        Some(other) => {
            print_usage();
            bail!("unknown command `{other}`");
        }
    }
}

fn print_usage() {
    eprintln!(
        "srpkg {} — .srpkg packaging tool\n\
         \n\
         USAGE:\n    \
         srpkg pack <input_dir> -o <output.srpkg>\n    \
         srpkg convert <input.txt> -o <output.srpkg> --source-lang <lang> --target-lang <lang> [options]\n\
         \n\
         pack:    the input dir must contain manifest.json plus the chapter files\n         \
         it references (content/*.json) and an optional cover asset.\n\
         \n\
         convert: turn a plain .txt into a .srpkg (auto chapter/paragraph/sentence\n         \
         splitting; tokens and translations left empty for later processing).\n         \
         Options:\n           \
         --title <text>          book title (default: input file stem)\n           \
         --author <name>         author; repeatable\n           \
         --source-lang <lang>    original language, e.g. ja (required)\n           \
         --target-lang <lang>    translation target, e.g. zh-CN (required)\n           \
         --chapter-pattern <re>  override the chapter-heading regex",
        env!("CARGO_PKG_VERSION")
    );
}

/// 解析 `pack` 参数：`<input_dir> -o <output>`（`-o` 亦可写在前）。
fn cmd_pack(args: &[String]) -> anyhow::Result<()> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                let val = args
                    .get(i + 1)
                    .context("`-o` requires an output path argument")?;
                output = Some(PathBuf::from(val));
                i += 2;
            }
            other if other.starts_with('-') => {
                bail!("unknown flag `{other}`");
            }
            other => {
                if input.is_some() {
                    bail!("unexpected extra argument `{other}`");
                }
                input = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }

    let input = input.context("missing <input_dir>; usage: srpkg pack <input_dir> -o <out>")?;
    let output = output.context("missing output; pass -o <output.srpkg>")?;

    let bytes = pack_dir(&input)?;

    std::fs::write(&output, &bytes)
        .with_context(|| format!("failed to write output `{}`", output.display()))?;

    println!(
        "packed {} ({} bytes) -> {}",
        input.display(),
        bytes.len(),
        output.display()
    );
    Ok(())
}

/// 从输入目录读取 manifest + 章节 + 封面，组装成 `.srpkg` 字节，并自检。
fn pack_dir(input: &Path) -> anyhow::Result<Vec<u8>> {
    let manifest_path = input.join("manifest.json");
    let manifest_raw = std::fs::read(&manifest_path)
        .with_context(|| format!("failed to read `{}`", manifest_path.display()))?;
    let manifest: Manifest = serde_json::from_slice(&manifest_raw)
        .with_context(|| format!("`{}` is not a valid manifest", manifest_path.display()))?;

    let mut builder = PackageBuilder::new(&manifest)?;

    // 打包过程中收集所有被引用的资产相对路径，去重后统一写入。
    // 用 BTreeSet：同一图片被多个块引用时只打一份，且顺序稳定（打包可复现）。
    let mut assets: BTreeSet<String> = BTreeSet::new();
    if let Some(cover) = &manifest.cover {
        assets.insert(cover.clone());
    }

    // 逐章：读取输入目录中对应文件，解析成 Chapter 再写入（顺带确认 JSON 合法）。
    for chapter_meta in &manifest.chapters {
        let ch_path = input.join(&chapter_meta.file);
        let raw = std::fs::read(&ch_path).with_context(|| {
            format!(
                "chapter `{}` file missing: `{}`",
                chapter_meta.id,
                ch_path.display()
            )
        })?;
        let chapter = load_chapter(&raw)
            .with_context(|| format!("`{}` is not a valid chapter", ch_path.display()))?;

        // 收集图片块引用的资产。校验交给 full_check（src 安全性等），这里只管收集。
        for block in &chapter.blocks {
            if block.block_type == BlockType::Image {
                if let Some(img) = &block.image {
                    assets.insert(img.src.clone());
                }
            }
        }

        builder.add_chapter(&chapter_meta.file, &chapter)?;
    }

    // 写入全部资产（封面 + 插图）。缺文件立即报错，避免打出引用悬空的包。
    for asset in &assets {
        let asset_path = input.join(asset);
        let asset_bytes = std::fs::read(&asset_path)
            .with_context(|| format!("asset missing: `{}`", asset_path.display()))?;
        builder.add_asset(asset, &asset_bytes)?;
    }

    let bytes = builder.finish()?;

    // 自检：产出的包必须能被运行时安全加载并通过完整校验。
    let mut reader = SafeZipReader::open(bytes.clone())
        .context("self-check failed: produced package could not be opened")?;
    validate::full_check(&mut reader).context("self-check failed: produced package is invalid")?;

    Ok(bytes)
}

/// 章节 JSON 支持两种输入格式，按字段探测：
/// - **完整格式**（含 `blocks`）：作者已手写句层（含 token 注音 / 逐句译文），直接采用。
///   精校内容走这条，打包器不改动其句划分。
/// - **源格式**（含 `paragraphs`）：仅有整段原文，打包器用 [`split_sentences`] 自动分句，
///   句 id 由 `<chapter_id>-<block序号>-<句序号>` 生成，token / 译文留空（待分词器 / AI 后续加工）。
///   刚导入未加工的书走这条。
///
/// 两个顶层字段都缺则报错（避免把结构错误的文件静默打成空章）。
fn load_chapter(raw: &[u8]) -> anyhow::Result<Chapter> {
    let value: serde_json::Value = serde_json::from_slice(raw).context("not valid JSON")?;

    if value.get("blocks").is_some() {
        let chapter: Chapter = serde_json::from_value(value).context("invalid full-format chapter")?;
        return Ok(chapter);
    }
    if value.get("paragraphs").is_some() {
        let src: SourceChapter =
            serde_json::from_value(value).context("invalid source-format chapter")?;
        return Ok(build_chapter_from_source(src));
    }
    bail!("chapter must contain either `blocks` (full format) or `paragraphs` (source format)");
}

/// 源格式章节：只有整段原文，分句 / 分词 / 翻译都由打包器或后续流程补齐。
#[derive(Debug, Deserialize)]
struct SourceChapter {
    chapter_id: String,
    #[serde(default)]
    paragraphs: Vec<SourceParagraph>,
}

/// 源格式段落。`kind` 缺省为 `paragraph`；`image` 段落带 `src`，其余带 `text`。
#[derive(Debug, Deserialize)]
struct SourceParagraph {
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
    // 图片段落字段。
    #[serde(default)]
    src: Option<String>,
    #[serde(default)]
    alt: Option<String>,
    #[serde(default)]
    caption: Option<String>,
}

fn default_kind() -> String {
    "paragraph".into()
}

/// 把源格式章节转成完整 `Chapter`：文本段自动分句成句层，图片段转图片块。
fn build_chapter_from_source(src: SourceChapter) -> Chapter {
    let mut blocks = Vec::new();

    for (bi, para) in src.paragraphs.into_iter().enumerate() {
        let block_id = format!("{}-b{:03}", src.chapter_id, bi + 1);

        if para.kind == "image" {
            let image_src = para.src.unwrap_or_default();
            blocks.push(Block {
                id: block_id,
                block_type: BlockType::Image,
                sentences: vec![],
                image: Some(srpkg_core::manifest::ImagePayload {
                    src: image_src,
                    alt: para.alt,
                    caption: para.caption,
                    width: None,
                    height: None,
                }),
                translation: None,
                notes: vec![],
            });
            continue;
        }

        let block_type = match para.kind.as_str() {
            "heading" => BlockType::Heading,
            "note" => BlockType::Note,
            _ => BlockType::Paragraph,
        };
        let text = para.text.unwrap_or_default();

        // 自动分句成句层；token / 译文留空，待分词器 / AI 后续加工。
        let sentences: Vec<Sentence> = split_sentences(&text)
            .into_iter()
            .enumerate()
            .map(|(si, s)| Sentence {
                id: format!("{block_id}-s{:03}", si + 1),
                text: s,
                tokens: vec![],
                translation: None,
            })
            .collect();

        // 分句结果可能为空（纯空白段），跳过以免打出无句的文本块（校验会拒）。
        if sentences.is_empty() {
            continue;
        }

        blocks.push(Block {
            id: block_id,
            block_type,
            sentences,
            image: None,
            translation: None,
            notes: vec![],
        });
    }

    Chapter {
        chapter_id: src.chapter_id,
        blocks,
    }
}

/// 解析 `convert` 参数并把一个 `.txt` 转成 `.srpkg`。
///
/// `<input.txt> -o <out> --source-lang <l> --target-lang <l> [--title t]
///  [--author a]... [--chapter-pattern re]`
fn cmd_convert(args: &[String]) -> anyhow::Result<()> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut title: Option<String> = None;
    let mut authors: Vec<String> = Vec::new();
    let mut source_lang: Option<String> = None;
    let mut target_lang: Option<String> = None;
    let mut chapter_pattern: Option<String> = None;

    // 需要取值的长选项统一走这个小助手，缺值即报错。
    let take = |args: &[String], i: usize, flag: &str| -> anyhow::Result<String> {
        args.get(i + 1)
            .cloned()
            .with_context(|| format!("`{flag}` requires a value"))
    };

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                output = Some(PathBuf::from(take(args, i, "-o")?));
                i += 2;
            }
            "--title" => {
                title = Some(take(args, i, "--title")?);
                i += 2;
            }
            "--author" => {
                authors.push(take(args, i, "--author")?);
                i += 2;
            }
            "--source-lang" => {
                source_lang = Some(take(args, i, "--source-lang")?);
                i += 2;
            }
            "--target-lang" => {
                target_lang = Some(take(args, i, "--target-lang")?);
                i += 2;
            }
            "--chapter-pattern" => {
                chapter_pattern = Some(take(args, i, "--chapter-pattern")?);
                i += 2;
            }
            other if other.starts_with('-') => {
                bail!("unknown flag `{other}`");
            }
            other => {
                if input.is_some() {
                    bail!("unexpected extra argument `{other}`");
                }
                input = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }

    let input = input.context("missing <input.txt>; usage: srpkg convert <input.txt> -o <out>")?;
    let output = output.context("missing output; pass -o <output.srpkg>")?;
    let source_lang = source_lang.context("missing --source-lang (e.g. ja)")?;
    let target_lang = target_lang.context("missing --target-lang (e.g. zh-CN)")?;

    // 标题缺省用文件名（去扩展名）；package_id 也从文件名派生，仅作来源标签。
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "untitled".to_string());
    let title = title.unwrap_or_else(|| stem.clone());

    let raw = std::fs::read(&input)
        .with_context(|| format!("failed to read `{}`", input.display()))?;
    // txt 假定 UTF-8。非法字节按 lossy 处理（个别乱码好过整篇拒绝）。
    let text = String::from_utf8_lossy(&raw);

    let options = txt::TxtOptions {
        chapter_pattern,
        ..txt::TxtOptions::default()
    };
    let raw_chapters = txt::parse(&text, &options)?;
    if raw_chapters.is_empty() {
        bail!("`{}` has no readable text", input.display());
    }

    let meta = Metadata {
        title,
        authors,
        source_lang,
        target_lang,
        package_id: format!("txt:{stem}"),
    };
    let converted = ingest::assemble(&meta, raw_chapters);

    let bytes = build_package(&converted)?;

    std::fs::write(&output, &bytes)
        .with_context(|| format!("failed to write output `{}`", output.display()))?;

    println!(
        "converted {} ({} chapters, {} bytes) -> {}",
        input.display(),
        converted.chapters.len(),
        bytes.len(),
        output.display()
    );
    Ok(())
}

/// 把内存中的转换产物写成 `.srpkg` 字节并自检（与 `pack_dir` 同样的收尾流程）。
fn build_package(converted: &ingest::ConvertedPackage) -> anyhow::Result<Vec<u8>> {
    let mut builder = PackageBuilder::new(&converted.manifest)?;
    for (file, chapter) in &converted.chapters {
        builder.add_chapter(file, chapter)?;
    }
    let bytes = builder.finish()?;

    // 自检：产出的包必须能被运行时安全加载并通过完整校验。
    let mut reader = SafeZipReader::open(bytes.clone())
        .context("self-check failed: produced package could not be opened")?;
    validate::full_check(&mut reader).context("self-check failed: produced package is invalid")?;

    Ok(bytes)
}
