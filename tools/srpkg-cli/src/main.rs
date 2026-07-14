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
use srpkg_core::ingest::{self, json, txt, Metadata};
use srpkg_core::manifest::{BlockType, Manifest};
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

/// 读取文件，读失败时附上「解析出的绝对路径 + 当前工作目录」。
///
/// 相对路径是相对**进程 CWD** 解析的（`cargo run` / 直接调 exe / 双击的 CWD 各不相同），
/// 最常见的失败就是「以为在 A 目录，实际在 B 目录」——把两者一并打出来，用户一眼自查。
fn read_file(path: &Path) -> anyhow::Result<Vec<u8>> {
    std::fs::read(path).with_context(|| {
        let abs = std::fs::canonicalize(path)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| {
                // 路径不存在时 canonicalize 也会失败：退回「CWD + 原样路径」拼出预期绝对路径。
                match std::env::current_dir() {
                    Ok(cwd) => cwd.join(path).display().to_string(),
                    Err(_) => path.display().to_string(),
                }
            });
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "<unknown>".to_string());
        format!(
            "failed to read `{}`\n  resolved to: {}\n  working dir: {}\n  (relative paths resolve against the working dir shown above)",
            path.display(),
            abs,
            cwd
        )
    })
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
    let manifest_raw = read_file(&manifest_path)?;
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
        let chapter = json::load_chapter(&raw)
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

    let raw = read_file(&input)?;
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
