use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
    if args.len() != 3 {
        bail!("usage: dictionary-pack <compiled-dictionary-dir> <metadata.json> <output-dir>");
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
    let archive_path = output.join(format!("{}-{}.zip", metadata.id, metadata.version));
    let installed_bytes = write_archive(&input, &archive_path)?;
    let archive_bytes = fs::metadata(&archive_path)?.len();
    let archive_sha256 = sha256_file(&archive_path)?;
    let entry = CatalogEntry {
        id: metadata.id,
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
