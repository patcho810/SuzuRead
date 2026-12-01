//! `.srpkg` 读取时的资源预算上限。
//!
//! 把 `.srpkg` 当不可信输入处理：解压前后都按这些常量约束，
//! 防止 zip bomb / 路径爆炸。调用方（reader）可在需要时覆盖。
//!
//! W1: 仅常量。真正的"边解压边计数"防御在 W2 的 `reader.rs` 落地。

/// 解压后所有 entry 累计字节上限（默认 512 MiB）。
pub const MAX_TOTAL_UNCOMPRESSED: u64 = 512 * 1024 * 1024;

/// 单个章节文件解压后字节上限（默认 32 MiB）。
pub const MAX_FILE_UNCOMPRESSED: u64 = 32 * 1024 * 1024;

/// manifest 解压后字节上限（默认 16 MiB，先读 manifest 判定是否继续）。
pub const MAX_MANIFEST_UNCOMPRESSED: u64 = 16 * 1024 * 1024;

/// 先于解压读取 manifest 的硬上限（默认 1 MiB）。
pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

/// zip 内 entry 数量上限（默认 4096）。
pub const MAX_ENTRIES: usize = 4096;

/// Inline marks per sentence; editing operations that would exceed it are refused.
pub const MAX_MARKS_PER_SENTENCE: usize = 256;

/// Inline images per sentence.
pub const MAX_INLINE_IMAGES_PER_SENTENCE: usize = 256;

/// 一次读取的资源预算，调用方可覆盖默认值。
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// 解压后所有 entry 累计字节上限。
    pub max_total_uncompressed: u64,
    /// 单个普通文件（章节等）解压后字节上限。
    pub max_file_uncompressed: u64,
    /// manifest 解压后字节上限。
    pub max_manifest_uncompressed: u64,
    /// zip 内 entry 数量上限。
    pub max_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_total_uncompressed: MAX_TOTAL_UNCOMPRESSED,
            max_file_uncompressed: MAX_FILE_UNCOMPRESSED,
            max_manifest_uncompressed: MAX_MANIFEST_UNCOMPRESSED,
            max_entries: MAX_ENTRIES,
        }
    }
}
