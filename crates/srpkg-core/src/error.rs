//! srpkg-core 错误类型。

use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),

    /// entry 名越出包根（绝对路径 / `..` / 反斜杠 / 控制字符等）。
    #[error("unsafe path in package: {0}")]
    UnsafePath(String),

    /// 单个 entry 解压后超过其大小上限。
    #[error("entry `{name}` exceeds size limit of {limit} bytes")]
    EntryTooLarge { name: String, limit: u64 },

    /// 全部 entry 解压后累计超过总上限。
    #[error("package uncompressed size exceeds total limit of {0} bytes")]
    TotalTooLarge(u64),

    /// zip 内 entry 数量超过上限。
    #[error("package has too many entries (limit {0})")]
    TooManyEntries(usize),

    /// manifest 引用的 entry 在包内不存在。
    #[error("missing entry: {0}")]
    MissingEntry(String),

    /// 包结构或内容违反 `.srpkg` 规范。
    #[error("invalid package: {0}")]
    InvalidPackage(String),

    /// 外部格式（txt 等）转换为 `.srpkg` 时的输入错误（空内容 / 非法正则等）。
    #[error("convert error: {0}")]
    Convert(String),

    /// EPUB 结构错误（缺 container.xml、包文档指向包外、XML 损坏等）。
    #[error("invalid EPUB: {0}")]
    Epub(String),

    /// 受 DRM 保护的电子书：正文或图片被加密（字体混淆不算）。
    #[error("book is DRM-protected: {0}")]
    Drm(String),
}
