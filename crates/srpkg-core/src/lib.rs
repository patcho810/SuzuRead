//! srpkg-core — `.srpkg` 格式的共享定义与读写 / 校验代码。
//!
//! 被 `src-tauri`（运行时读取）与 `srpkg-cli`（打包）共同依赖，
//! 保证打包侧与运行时对同一格式的理解一致。
//!
//! W2: 格式结构 + SafeZipReader + writer + validate 落地。

pub mod assets;
pub mod error;
pub mod ingest;
pub mod layout;
pub mod limits;
pub mod manifest;
pub mod reader;
pub mod segment;
pub mod validate;
mod validate_layout;
pub mod writer;
pub mod zip_safe;

pub use error::{Error, Result};
pub use reader::SafeZipReader;
pub use segment::split_sentences;
pub use writer::PackageBuilder;

/// 计算字节内容的 SHA-256 十六进制摘要。
///
/// 用于 `.srpkg` 去重（DB `packages.checksum`）：同一份包内容无论来源路径如何，
/// checksum 一致即视为同一包。
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::new().chain_update(bytes).finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}
