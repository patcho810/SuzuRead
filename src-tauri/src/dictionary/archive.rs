use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Write},
    path::Path,
};

use zip::ZipArchive;

use super::catalog::{ResourceKind, MAX_EXTRACTED_BYTES};
use crate::error::{AppError, Result};

pub(super) const TOKENIZER_REQUIRED_FILES: [&str; 8] = [
    "char_def.bin",
    "dict.da",
    "dict.vals",
    "dict.words",
    "dict.wordsidx",
    "matrix.mtx",
    "unk.bin",
    "LICENSE.txt",
];
pub(super) const LEXICON_REQUIRED_FILES: [&str; 3] =
    ["jmdict.sqlite3", "LICENSE.txt", "SOURCE.json"];

pub(super) fn extract_dictionary_archive(
    archive_path: &Path,
    output_dir: &Path,
    limit: u64,
    kind: ResourceKind,
) -> Result<()> {
    let required: &[&str] = match kind {
        ResourceKind::Tokenizer => &TOKENIZER_REQUIRED_FILES,
        ResourceKind::Lexicon => &LEXICON_REQUIRED_FILES,
    };
    extract_files(archive_path, output_dir, limit, required)
}

pub(super) fn extract_english_archive(
    archive_path: &Path,
    output_dir: &Path,
    limit: u64,
) -> Result<()> {
    extract_files(
        archive_path,
        output_dir,
        limit,
        &["ecdict.sqlite3", "LICENSE.txt", "SOURCE.json"],
    )
}

fn extract_files(
    archive_path: &Path,
    output_dir: &Path,
    limit: u64,
    required: &[&str],
) -> Result<()> {
    std::fs::create_dir_all(output_dir)?;
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    let allowed = required.iter().copied().collect::<HashSet<_>>();
    let mut seen = HashSet::new();
    let mut total = 0u64;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if !allowed.contains(name.as_str()) || entry.is_dir() {
            return Err(AppError::Other(format!(
                "unexpected dictionary archive entry `{name}`"
            )));
        }
        if !seen.insert(name.clone()) {
            return Err(AppError::Other(format!(
                "duplicate dictionary archive entry `{name}`"
            )));
        }
        let mut output = File::create(output_dir.join(&name))?;
        let mut entry_bytes = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            total = total
                .checked_add(read as u64)
                .ok_or_else(|| AppError::Other("dictionary extracted size overflow".into()))?;
            entry_bytes += read as u64;
            if (name == "SOURCE.json" || name == "LICENSE.txt") && entry_bytes > 1024 * 1024 {
                return Err(AppError::Other(
                    "dictionary metadata exceeds size limit".into(),
                ));
            }
            if total > limit || total > MAX_EXTRACTED_BYTES {
                return Err(AppError::Other(
                    "dictionary archive exceeds extracted size limit".into(),
                ));
            }
            output.write_all(&buffer[..read])?;
        }
    }

    for required_file in required {
        if !seen.contains(*required_file) {
            return Err(AppError::Other(format!(
                "dictionary archive is missing `{required_file}`"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use uuid::Uuid;
    use zip::{write::SimpleFileOptions, ZipWriter};

    use super::*;

    #[test]
    fn extracts_only_complete_whitelisted_archives() {
        let root =
            std::env::temp_dir().join(format!("suzuread-dictionary-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("valid.zip");
        write_test_archive(&archive, TOKENIZER_REQUIRED_FILES.as_slice(), 8);
        let output = root.join("out");
        extract_dictionary_archive(&archive, &output, 1024, ResourceKind::Tokenizer).unwrap();
        for name in TOKENIZER_REQUIRED_FILES {
            assert!(output.join(name).is_file());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_missing_unexpected_and_oversized_archive_entries() {
        let root =
            std::env::temp_dir().join(format!("suzuread-dictionary-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();

        let missing = root.join("missing.zip");
        write_test_archive(&missing, &TOKENIZER_REQUIRED_FILES[..6], 8);
        assert!(extract_dictionary_archive(
            &missing,
            &root.join("missing-out"),
            1024,
            ResourceKind::Tokenizer,
        )
        .is_err());

        let mut names = TOKENIZER_REQUIRED_FILES.to_vec();
        names.push("../escape");
        let unexpected = root.join("unexpected.zip");
        write_test_archive(&unexpected, &names, 8);
        assert!(extract_dictionary_archive(
            &unexpected,
            &root.join("unexpected-out"),
            1024,
            ResourceKind::Tokenizer,
        )
        .is_err());

        let oversized = root.join("oversized.zip");
        write_test_archive(&oversized, TOKENIZER_REQUIRED_FILES.as_slice(), 64);
        assert!(extract_dictionary_archive(
            &oversized,
            &root.join("oversized-out"),
            100,
            ResourceKind::Tokenizer,
        )
        .is_err());

        std::fs::remove_dir_all(root).unwrap();
    }

    fn write_test_archive(path: &Path, names: &[&str], bytes_per_file: usize) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for name in names {
            writer.start_file(name, options).unwrap();
            writer.write_all(&vec![7; bytes_per_file]).unwrap();
        }
        writer.finish().unwrap();
    }
}
