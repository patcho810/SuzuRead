//! 处理层错误。核心格式的错误已在 `srpkg-core` 定义；本 crate 只加处理相关的。

use thiserror::Error;

#[derive(Debug, Error)]
pub enum LangError {
    /// 分词器初始化失败（词典加载 / 内嵌资源读取等）。
    #[error("failed to initialize tokenizer: {0}")]
    Init(String),

    /// 分词过程中出错（几乎不会触发——lindera 对合法 UTF-8 输入总能给出结果）。
    #[error("tokenize failed: {0}")]
    Tokenize(String),
}

pub type LangResult<T> = std::result::Result<T, LangError>;
