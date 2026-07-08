//! `.srpkg` 打包写入。
//!
//! 供 `srpkg-cli` 使用：把 manifest + 章节 JSON + 可选资产写成一个 zip 容器。
//! 写入侧也走 [`sanitize_entry_name`]，保证产出的包路径同样合法（避免自产不可读的包）。

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::Result;
use crate::manifest::{Chapter, Manifest};
use crate::reader::{sanitize_entry_name, MANIFEST_PATH};

/// 构建一个 `.srpkg` 的内容，最终 [`finish`] 成字节。
///
/// [`finish`]: PackageBuilder::finish
pub struct PackageBuilder {
    writer: ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
}

impl PackageBuilder {
    /// 以 manifest 起头新建一个包。manifest 立即写入 `manifest.json`。
    pub fn new(manifest: &Manifest) -> Result<Self> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut builder = Self {
            writer: ZipWriter::new(Cursor::new(Vec::new())),
            options,
        };
        let json = serde_json::to_vec_pretty(manifest)?;
        builder.write_raw(MANIFEST_PATH, &json)?;
        Ok(builder)
    }

    /// 写入一章正文到其在 manifest 中登记的 `file` 路径。
    pub fn add_chapter(&mut self, file: &str, chapter: &Chapter) -> Result<()> {
        let json = serde_json::to_vec_pretty(chapter)?;
        self.write_raw(file, &json)
    }

    /// 写入一份任意资产（封面 / 插图等）。
    pub fn add_asset(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.write_raw(path, bytes)
    }

    /// 收尾并返回完整的 `.srpkg` 字节。
    pub fn finish(self) -> Result<Vec<u8>> {
        let cursor = self.writer.finish()?;
        Ok(cursor.into_inner())
    }

    fn write_raw(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        sanitize_entry_name(path)?;
        self.writer.start_file(path, self.options)?;
        self.writer.write_all(bytes)?;
        Ok(())
    }
}
