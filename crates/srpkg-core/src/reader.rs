//! `.srpkg` 的安全读取层。
//!
//! `.srpkg` 是不可信输入：所有从 zip 取内容的路径都必须经过 [`SafeZipReader`]，
//! 由它统一做**路径合法化**与**资源预算**防御（zip bomb / 路径逃逸）。
//!
//! 防御要点（见项目 log「Zip 安全」）：
//! - 路径：拒绝绝对路径、`..` 段、反斜杠、控制字符；逐段校验，禁止逃逸出包根。
//! - 大小：**不信任** zip header 报的 `uncompressed_size`，一律用
//!   `Read::take(limit)` 边解压边计数；单文件超限或累计超限立即中止。
//! - 数量：entry 数超 `max_entries` 直接拒绝。

use std::collections::HashSet;
use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::manifest::Manifest;

/// manifest 在包内的固定路径。
pub const MANIFEST_PATH: &str = "manifest.json";

/// 一个已加载进内存的 `.srpkg`。
///
/// 持有整个 zip 的字节缓冲 + 解析后的 [`Manifest`]。章节按需 [`read_chapter_raw`]
/// 读取（不预先全解压，也不落地到磁盘）。
///
/// [`read_chapter_raw`]: SafeZipReader::read_chapter_raw
pub struct SafeZipReader {
    archive: ZipArchive<Cursor<Vec<u8>>>,
    limits: Limits,
    manifest: Manifest,
    read_entries: HashSet<String>,
    total_read: u64,
}

impl SafeZipReader {
    /// 用默认预算从内存字节打开。
    pub fn open(bytes: Vec<u8>) -> Result<Self> {
        Self::open_with_limits(bytes, Limits::default())
    }

    /// 用指定预算从内存字节打开：校验 entry 数、路径合法性，读取并解析 manifest。
    pub fn open_with_limits(bytes: Vec<u8>, limits: Limits) -> Result<Self> {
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

        // 预扫所有 entry 名，尽早拒绝越界路径与非常规条目。
        let mut names = HashSet::new();
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            // 目录条目本身不承载内容，跳过路径校验（其下文件仍会各自校验）。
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

        // 先读 manifest 决定是否继续。
        let manifest_limit = limits
            .max_manifest_uncompressed
            .min(limits.max_total_uncompressed);
        let manifest_bytes = read_entry_capped(&mut archive, MANIFEST_PATH, manifest_limit)
            .map_err(|error| {
                total_limit_error(
                    error,
                    manifest_limit < limits.max_manifest_uncompressed,
                    limits.max_total_uncompressed,
                )
            })?
            .ok_or_else(|| Error::MissingEntry(MANIFEST_PATH.to_string()))?;
        let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
        let total_read = manifest_bytes.len() as u64;
        if total_read > limits.max_total_uncompressed {
            return Err(Error::TotalTooLarge(limits.max_total_uncompressed));
        }

        Ok(Self {
            archive,
            limits,
            manifest,
            read_entries: HashSet::from([MANIFEST_PATH.to_owned()]),
            total_read,
        })
    }

    /// 已解析的 manifest。
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// 按包内相对路径读取一个 entry 的原始字节，受单文件预算约束。
    ///
    /// 路径会先经 [`sanitize_entry_name`] 校验。entry 不存在返回 `Ok(None)`。
    pub fn read_entry(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        sanitize_entry_name(path)?;
        let unread = !self.read_entries.contains(path);
        let remaining = self
            .limits
            .max_total_uncompressed
            .saturating_sub(self.total_read);
        let limit = if unread {
            remaining.min(self.limits.max_file_uncompressed)
        } else {
            self.limits.max_file_uncompressed
        };
        let bytes = read_entry_capped(&mut self.archive, path, limit).map_err(|error| {
            total_limit_error(
                error,
                unread && remaining < self.limits.max_file_uncompressed,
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

    /// 读取章节 JSON 原始字节（不解析）。entry 不存在返回 `MissingEntry`。
    pub fn read_chapter_raw(&mut self, file: &str) -> Result<Vec<u8>> {
        self.read_entry(file)?
            .ok_or_else(|| Error::MissingEntry(file.to_string()))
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

#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::{
        ingest::{self, txt, Metadata},
        PackageBuilder,
    };

    fn package() -> (Vec<u8>, u64) {
        let metadata = Metadata {
            title: "Test".into(),
            authors: vec![],
            source_lang: "ja".into(),
            target_lang: "zh".into(),
            package_id: "test".into(),
        };
        let converted = ingest::assemble(
            &metadata,
            txt::parse("text", &txt::TxtOptions::default()).unwrap(),
        );
        let size = serde_json::to_vec_pretty(&converted.manifest)
            .unwrap()
            .len() as u64;
        let mut builder = PackageBuilder::new(&converted.manifest).unwrap();
        builder.add_asset("assets/one.txt", &[1; 16]).unwrap();
        builder.add_asset("assets/two.txt", &[2; 16]).unwrap();
        (builder.finish().unwrap(), size)
    }
    #[test]
    fn cumulative_limit_counts_manifest_and_unique_entries() {
        let (bytes, size) = package();
        let mut reader = SafeZipReader::open_with_limits(
            bytes,
            Limits {
                max_total_uncompressed: size + 24,
                ..Default::default()
            },
        )
        .unwrap();
        reader.read_entry("assets/one.txt").unwrap();
        reader.read_entry("assets/one.txt").unwrap();
        assert!(matches!(
            reader.read_entry("assets/two.txt"),
            Err(Error::TotalTooLarge(_))
        ));
        assert_eq!(reader.total_read, size + 16);
    }
    #[test]
    fn file_limit_and_manifest_total_limit_remain_distinct() {
        let (bytes, size) = package();
        let mut reader = SafeZipReader::open_with_limits(
            bytes.clone(),
            Limits {
                max_file_uncompressed: 8,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(matches!(
            reader.read_entry("assets/one.txt"),
            Err(Error::EntryTooLarge { .. })
        ));
        assert!(matches!(
            SafeZipReader::open_with_limits(
                bytes,
                Limits {
                    max_total_uncompressed: size - 1,
                    ..Default::default()
                }
            ),
            Err(Error::TotalTooLarge(_))
        ));
    }
    #[test]
    fn duplicate_archive_paths_are_rejected() {
        let (mut bytes, _) = package();
        let from = b"assets/two.txt";
        let to = b"assets/one.txt";
        for index in 0..=bytes.len() - from.len() {
            if &bytes[index..index + from.len()] == from {
                bytes[index..index + from.len()].copy_from_slice(to);
            }
        }
        assert!(SafeZipReader::open(bytes).is_err());
    }
}
