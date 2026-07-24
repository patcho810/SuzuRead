use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

const REQUIRED_FILES: [&str; 7] = [
    "char_def.bin",
    "dict.da",
    "dict.vals",
    "dict.words",
    "dict.wordsidx",
    "matrix.mtx",
    "unk.bin",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageMetadata {
    id: String,
    language: String,
    display_name: String,
    engine: String,
    version: String,
    archive_url: String,
    license_name: String,
    license_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogEntry {
    id: String,
    kind: &'static str,
    language: String,
    display_name: String,
    engine: String,
    version: String,
    archive_url: String,
    archive_sha256: String,
    archive_bytes: u64,
    installed_bytes: u64,
    license_name: String,
    license_url: String,
}

fn main() -> Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() == 2 && args[0] == "--verify" {
        return verify_archive(Path::new(&args[1]));
    }
    if args.len() != 3 {
        bail!(
            "usage: dictionary-pack <compiled-dictionary-dir> <metadata.json> <output-dir>\n       dictionary-pack --verify <released.zip>"
        );
    }
    let input = PathBuf::from(&args[0]);
    let metadata_path = PathBuf::from(&args[1]);
    let output = PathBuf::from(&args[2]);

    let metadata: PackageMetadata = serde_json::from_slice(
        &fs::read(&metadata_path)
            .with_context(|| format!("read metadata `{}`", metadata_path.display()))?,
    )
    .context("parse package metadata")?;
    validate_metadata(&metadata)?;

    let license_path = input.join("LICENSE.txt");
    if !license_path.is_file() {
        bail!("missing `{}`", license_path.display());
    }
    for name in REQUIRED_FILES {
        let path = input.join(name);
        if !path.is_file() {
            bail!("missing `{}`", path.display());
        }
    }

    fs::create_dir_all(&output)?;
    verify_dictionary(&input)?;
    let archive_path = output.join(format!("{}-{}.zip", metadata.id, metadata.version));
    let installed_bytes = write_archive(&input, &archive_path)?;
    let archive_bytes = fs::metadata(&archive_path)?.len();
    let archive_sha256 = sha256_file(&archive_path)?;
    let entry = CatalogEntry {
        id: metadata.id,
        kind: "tokenizer",
        language: metadata.language,
        display_name: metadata.display_name,
        engine: metadata.engine,
        version: metadata.version,
        archive_url: metadata.archive_url,
        archive_sha256,
        archive_bytes,
        installed_bytes,
        license_name: metadata.license_name,
        license_url: metadata.license_url,
    };
    let entry_path = output.join("catalog-entry.json");
    fs::write(&entry_path, serde_json::to_vec_pretty(&entry)?)?;
    println!("archive: {}", archive_path.display());
    println!("catalog entry: {}", entry_path.display());
    Ok(())
}

fn verify_archive(archive_path: &Path) -> Result<()> {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = env::temp_dir().join(format!("suzuread-ipadic-verify-{suffix}"));
    fs::create_dir_all(&root)?;
    let result = (|| {
        let file = File::open(archive_path)?;
        let mut archive = ZipArchive::new(file)?;
        let allowed = REQUIRED_FILES
            .into_iter()
            .chain(["LICENSE.txt"])
            .collect::<std::collections::HashSet<_>>();
        let mut seen = std::collections::HashSet::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let name = entry.name().to_string();
            if entry.is_dir() || !allowed.contains(name.as_str()) || !seen.insert(name.clone()) {
                bail!("unexpected or duplicate archive entry `{name}`");
            }
            let mut output = File::create(root.join(&name))?;
            std::io::copy(&mut entry, &mut output)?;
        }
        if seen.len() != allowed.len() {
            bail!("released archive is missing required files");
        }
        verify_dictionary(&root)
    })();
    let _ = fs::remove_dir_all(&root);
    result?;
    println!("verified: {}", archive_path.display());
    Ok(())
}

fn verify_dictionary(input: &Path) -> Result<()> {
    let tokenizer = srpkg_lang::registry::load("ja", input)
        .context("load generated IPAdic dictionary")?
        .context("Japanese tokenizer feature is unavailable")?;
    let tokens = tokenizer
        .tokenize("日本語をテストします。")
        .context("run IPAdic golden sentence")?;
    let japanese = tokens
        .iter()
        .find(|token| token.surface == "日本語")
        .context("golden sentence did not contain 日本語")?;
    if japanese.lemma.as_deref() != Some("日本語")
        || japanese.phonetic.as_deref() != Some("にほんご")
        || japanese.pos.as_deref() != Some("名詞")
        || (japanese.s, japanese.e) != (0, 3)
    {
        bail!("unexpected 日本語 token fields: {japanese:?}");
    }

    let supplementary = tokenizer
        .tokenize("𩸽を食べる")
        .context("tokenize supplementary-plane character")?;
    if supplementary.first().map(|token| token.s) != Some(0)
        || supplementary.first().map(|token| token.e) != Some(2)
    {
        bail!("supplementary-plane UTF-16 offsets are invalid");
    }
    if !tokenizer.tokenize("  \t\n")?.is_empty() {
        bail!("whitespace-only input must return no tokens");
    }
    Ok(())
}

fn validate_metadata(value: &PackageMetadata) -> Result<()> {
    if value.engine != "lindera-ipadic" || value.language != "ja" {
        bail!("first release supports only engine=lindera-ipadic and language=ja");
    }
    for (label, component) in [("id", &value.id), ("version", &value.version)] {
        if component.is_empty()
            || !component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        {
            bail!("{label} contains unsafe characters");
        }
    }
    for (label, url) in [
        ("archiveUrl", &value.archive_url),
        ("licenseUrl", &value.license_url),
    ] {
        if !url.starts_with("https://github.com/") {
            bail!("{label} must be an HTTPS github.com URL");
        }
    }
    Ok(())
}

fn write_archive(input: &Path, output: &Path) -> Result<u64> {
    let file = File::create(output)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let mut installed_bytes = 0u64;
    for name in REQUIRED_FILES.into_iter().chain(["LICENSE.txt"]) {
        let bytes = fs::read(input.join(name))?;
        installed_bytes = installed_bytes
            .checked_add(bytes.len() as u64)
            .context("installed size overflow")?;
        zip.start_file(name, options)?;
        zip.write_all(&bytes)?;
    }
    zip.finish()?;
    Ok(installed_bytes)
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
