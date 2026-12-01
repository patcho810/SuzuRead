//! `.srpkg` 的安全读取层。
//!
//! `.srpkg` 是不可信输入：所有从 zip 取内容的路径都必须经过 [`SafeZipReader`]。
//! 路径合法化、重复条目、条目数与按实际解压字节计数的预算都在共用的下层
//! [`crate::zip_safe::SafeZip`] 里完成（EPUB 导入用同一层）；这里只加上 manifest。

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::manifest::Manifest;
use crate::zip_safe::SafeZip;

pub use crate::zip_safe::sanitize_entry_name;

/// manifest 在包内的固定路径。
pub const MANIFEST_PATH: &str = "manifest.json";

/// 一个已加载进内存的 `.srpkg`：安全 ZIP + 解析后的 [`Manifest`]。章节按需读取。
pub struct SafeZipReader {
    zip: SafeZip,
    manifest: Manifest,
}

impl SafeZipReader {
    /// 用默认预算从内存字节打开。
    pub fn open(bytes: Vec<u8>) -> Result<Self> {
        Self::open_with_limits(bytes, Limits::default())
    }

    /// 用指定预算从内存字节打开：校验条目，再按 manifest 预算读取并解析 manifest。
    pub fn open_with_limits(bytes: Vec<u8>, limits: Limits) -> Result<Self> {
        let mut zip = SafeZip::open(bytes, limits)?;
        let manifest_bytes = zip
            .read_limited(MANIFEST_PATH, limits.max_manifest_uncompressed)?
            .ok_or_else(|| Error::MissingEntry(MANIFEST_PATH.to_string()))?;
        let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
        Ok(Self { zip, manifest })
    }

    /// 已解析的 manifest。
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn limits(&self) -> &Limits {
        self.zip.limits()
    }

    /// 按包内相对路径读取一个 entry 的原始字节，受单文件与累计预算约束。
    /// 路径先经 [`sanitize_entry_name`] 校验；entry 不存在返回 `Ok(None)`。
    pub fn read_entry(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        self.zip.read(path)
    }

    /// Whether a file entry exists, without decompressing it.
    pub fn contains(&self, path: &str) -> bool {
        self.zip.contains(path)
    }

    /// 读取章节 JSON 原始字节（不解析）。entry 不存在返回 `MissingEntry`。
    pub fn read_chapter_raw(&mut self, file: &str) -> Result<Vec<u8>> {
        self.read_entry(file)?
            .ok_or_else(|| Error::MissingEntry(file.to_string()))
    }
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
        assert_eq!(reader.zip.total_read(), size + 16);
        assert!(matches!(
            reader.read_entry("assets/two.txt"),
            Err(Error::TotalTooLarge(_))
        ));
        // The refused read inflated the 8 remaining bytes plus one before stopping; that
        // work counts, so the budget is now spent and cannot be probed again for free.
        assert_eq!(reader.zip.total_read(), size + 16 + 9);
        assert!(reader.read_entry("assets/two.txt").is_err());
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
