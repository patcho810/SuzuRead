//! Safe access to an untrusted ZIP (`.srpkg`, EPUB): the shared lower layer.
//!
//! - Paths: every file entry name must pass [`sanitize_entry_name`] (no absolute paths,
//!   `..`, backslashes, drive letters or control characters); duplicate names are rejected
//!   by counting the raw central-directory records (the zip crate collapses equal names).
//! - Size: the header's uncompressed size is never trusted; reads count bytes while
//!   decompressing with `Read::take(limit + 1)`, per entry and cumulatively.
//! - Count: more than `max_entries` entries is rejected before anything is read.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::limits::Limits;

/// An in-memory ZIP whose entry names were checked at open and whose reads are budgeted.
pub struct SafeZip {
    archive: ZipArchive<Cursor<Vec<u8>>>,
    limits: Limits,
    read_entries: HashSet<String>,
    total_read: u64,
}

impl SafeZip {
    pub fn open(bytes: Vec<u8>, limits: Limits) -> Result<Self> {
        // zip 2.x collapses equal names into a map. Count the original directory
        // records before trusting len(), otherwise duplicate entries are invisible.
        let directory = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
        check_directory_records(
            &bytes,
            directory.central_directory_start(),
            directory.len(),
            limits.max_entries,
        )?;
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        if archive.len() > limits.max_entries {
            return Err(Error::TooManyEntries(limits.max_entries));
        }
        let mut names = HashSet::new();
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            // Directory entries carry no content; the files under them are checked one by one.
            if entry.is_dir() {
                continue;
            }
            let name = entry.name();
            sanitize_entry_name(name)?;
            if !names.insert(name.to_owned()) {
                return Err(Error::InvalidPackage(format!(
                    "duplicate zip entry: {name}"
                )));
            }
        }
        Ok(Self {
            archive,
            limits,
            read_entries: HashSet::new(),
            total_read: 0,
        })
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Bytes decompressed so far, counting each entry once.
    pub fn total_read(&self) -> u64 {
        self.total_read
    }

    /// Whether a file entry exists, without decompressing it.
    pub fn contains(&self, path: &str) -> bool {
        self.archive.index_for_name(path).is_some()
    }

    /// Names of all file entries (directory entries excluded).
    pub fn file_names(&self) -> impl Iterator<Item = &str> {
        self.archive
            .file_names()
            .filter(|name| !name.ends_with('/'))
    }

    /// Read an entry under the default per-file budget. A missing entry is `Ok(None)`.
    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        self.read_limited(path, self.limits.max_file_uncompressed)
    }

    /// Read an entry under `file_limit`; a first read is also bounded by what remains of the
    /// cumulative budget. Re-reading an entry that was read successfully does not count
    /// against the total again; a refused oversized read still counts what it inflated, so
    /// retrying (or many oversized entries) cannot get around the total budget.
    pub fn read_limited(&mut self, path: &str, file_limit: u64) -> Result<Option<Vec<u8>>> {
        sanitize_entry_name(path)?;
        let unread = !self.read_entries.contains(path);
        let remaining = self
            .limits
            .max_total_uncompressed
            .saturating_sub(self.total_read);
        let limit = if unread {
            remaining.min(file_limit)
        } else {
            file_limit
        };
        let result = read_entry_capped(&mut self.archive, path, limit);
        if unread && matches!(result, Err(Error::EntryTooLarge { .. })) {
            self.total_read = self.total_read.saturating_add(limit.saturating_add(1));
        }
        let bytes = result.map_err(|error| {
            total_limit_error(
                error,
                unread && remaining < file_limit,
                self.limits.max_total_uncompressed,
            )
        })?;
        if let Some(bytes) = &bytes {
            if self.read_entries.insert(path.to_owned()) {
                self.total_read += bytes.len() as u64;
            }
        }
        Ok(bytes)
    }
}

fn check_directory_records(
    bytes: &[u8],
    start: u64,
    unique_count: usize,
    maximum: usize,
) -> Result<()> {
    let invalid = || Error::InvalidPackage("invalid zip central directory".into());
    let mut offset = usize::try_from(start).map_err(|_| invalid())?;
    let mut count = 0;
    while bytes.get(offset..offset.saturating_add(4)) == Some(b"PK\x01\x02") {
        let header = bytes
            .get(offset..offset.checked_add(46).ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        let length = |index| usize::from(u16::from_le_bytes([header[index], header[index + 1]]));
        offset = offset
            .checked_add(46 + length(28) + length(30) + length(32))
            .ok_or_else(invalid)?;
        if offset > bytes.len() {
            return Err(invalid());
        }
        count += 1;
        if count > maximum {
            return Err(Error::TooManyEntries(maximum));
        }
    }
    if count != unique_count {
        return Err(Error::InvalidPackage("duplicate zip entry names".into()));
    }
    Ok(())
}

fn total_limit_error(error: Error, total_is_limiting: bool, total_limit: u64) -> Error {
    if total_is_limiting && matches!(error, Error::EntryTooLarge { .. }) {
        Error::TotalTooLarge(total_limit)
    } else {
        error
    }
}

/// 校验 zip entry 名，拒绝任何可能逃逸出包根的形态。
///
/// 拒绝：空名、绝对路径（`/` 开头或 `C:` 盘符）、反斜杠、任意 `..` 段、
/// `.` 段、控制字符。合法路径示例：`content/ch01.json`、`assets/cover.jpg`。
pub fn sanitize_entry_name(name: &str) -> Result<()> {
    let reject = |reason: &str| Err(Error::UnsafePath(format!("{name:?}: {reason}")));

    if name.is_empty() {
        return reject("empty name");
    }
    if name.contains('\\') {
        return reject("backslash not allowed");
    }
    if name.starts_with('/') {
        return reject("absolute path not allowed");
    }
    // Windows 盘符形态，如 `C:...`。
    if name.chars().nth(1) == Some(':') {
        return reject("drive-letter path not allowed");
    }
    if name.chars().any(|c| c.is_control()) {
        return reject("control character not allowed");
    }

    for seg in name.split('/') {
        match seg {
            "" => return reject("empty path segment"),
            "." => return reject("`.` segment not allowed"),
            ".." => return reject("`..` segment not allowed"),
            _ => {}
        }
    }

    Ok(())
}

/// 从 archive 读取指定名字的 entry，用 `Read::take(limit)` 边读边计数。
///
/// - entry 不存在：`Ok(None)`。
/// - 读满 `limit` 仍有剩余字节：`Err(EntryTooLarge)`（不信任 header 报的大小）。
fn read_entry_capped(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    name: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>> {
    let mut entry = match archive.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(Error::Zip(e)),
    };

    // 读到 limit + 1 字节：若确实读出了 limit+1 字节，说明超限。
    let mut buf = Vec::new();
    let read = entry
        .by_ref()
        .take(limit.saturating_add(1))
        .read_to_end(&mut buf)? as u64;
    if read > limit {
        return Err(Error::EntryTooLarge {
            name: name.to_string(),
            limit,
        });
    }

    Ok(Some(buf))
}

/// Test fixtures: ZIPs with arbitrary (also hostile) entry names, written without checks.
#[cfg(test)]
pub(crate) mod fixtures {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::zip;
    use super::*;

    #[test]
    fn hostile_entry_names_are_rejected_at_open() {
        for name in [
            "../evil.txt",
            "a/../../evil.txt",
            "/etc/passwd",
            "C:/Windows/evil.dll",
            "a\\b.txt",
            "a/./b.txt",
            "a//b.txt",
            "bad\u{7}name.txt",
        ] {
            let bytes = zip(&[("ok.txt", b"x"), (name, b"x")]);
            assert!(
                SafeZip::open(bytes, Limits::default()).is_err(),
                "{name:?} should be rejected"
            );
        }
        assert!(SafeZip::open(zip(&[("OEBPS/a b.xhtml", b"x")]), Limits::default()).is_ok());
    }

    #[test]
    fn duplicate_entries_are_rejected() {
        let mut bytes = zip(&[("one.txt", b"1"), ("two.txt", b"2")]);
        let (from, to) = (b"two.txt", b"one.txt");
        for index in 0..=bytes.len() - from.len() {
            if &bytes[index..index + from.len()] == from {
                bytes[index..index + from.len()].copy_from_slice(to);
            }
        }
        assert!(SafeZip::open(bytes, Limits::default()).is_err());
    }

    #[test]
    fn entry_count_and_read_budgets_hold() {
        let names: Vec<String> = (0..5).map(|i| format!("f{i}.txt")).collect();
        let entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        let small = Limits {
            max_entries: 4,
            ..Default::default()
        };
        assert!(matches!(
            SafeZip::open(zip(&entries), small),
            Err(Error::TooManyEntries(4))
        ));

        // A highly compressible entry: tiny in the archive, large once inflated.
        let bomb = vec![0u8; 64 * 1024];
        let limits = Limits {
            max_file_uncompressed: 1024,
            ..Default::default()
        };
        let mut archive = SafeZip::open(zip(&[("bomb.bin", &bomb)]), limits).unwrap();
        assert!(matches!(
            archive.read("bomb.bin"),
            Err(Error::EntryTooLarge { .. })
        ));
        assert!(archive.read("missing.bin").unwrap().is_none());
        assert!(archive.read("../escape").is_err());
    }

    #[test]
    fn refused_oversized_reads_still_count_against_the_total() {
        let bomb = vec![0u8; 64 * 1024];
        let names: Vec<String> = (0..8).map(|i| format!("big{i}.bin")).collect();
        let entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &bomb[..])).collect();
        let limits = Limits {
            max_file_uncompressed: 1024,
            max_total_uncompressed: 4096,
            ..Default::default()
        };
        // Many different oversized entries: the inflated bytes add up until the total stops it.
        let mut archive = SafeZip::open(zip(&entries), limits).unwrap();
        let errors: Vec<_> = names.iter().map(|n| archive.read(n).unwrap_err()).collect();
        assert!(matches!(errors[0], Error::EntryTooLarge { .. }));
        assert!(errors
            .iter()
            .any(|e| matches!(e, Error::TotalTooLarge(4096))));
        assert!(archive.total_read() <= 4096 + 1025);
        // Retrying the same oversized entry is no way around it either.
        let mut archive = SafeZip::open(zip(&entries), limits).unwrap();
        let retries: Vec<_> = (0..8)
            .map(|_| archive.read("big0.bin").unwrap_err())
            .collect();
        assert!(retries
            .iter()
            .any(|e| matches!(e, Error::TotalTooLarge(4096))));
    }
}
