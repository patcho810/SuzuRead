//! SuzuRead 多语言处理层 —— 分词器 trait + 具体语言实现。
//!
//! 边界（对齐 CLAUDE.md 分层）：
//! - `srpkg-core` 是**格式契约**：定义 `Manifest` / `Chapter` / `Block` / `Sentence` / `Token`，
//!   不做语言处理。任何"从 text 生成 tokens"的逻辑都不该塞进 core。
//! - `srpkg-lang` 是**处理层**：吃 `str`，吐 `Vec<Token>`（`srpkg-core` 的类型）。
//!   不知道 `.srpkg`、不做 zip、不碰 DB。
//! - 计划中的消费者：`srpkg-cli`（`pack --tokenize=ja` / `tokenize`）与 `src-tauri`
//!   （工坊侧一键分词命令）。硬词典落地后再接入。
//!
//! 输出的 `Token.s` / `Token.e` 是**相对句 `text` 的 UTF-16 code unit 偏移**
//! （spec 2.1 规定），由本 crate 内部把 lindera 给出的 byte offset 转过来。
//! 边界不落在字符中间——lindera 保证按 UTF-8 char 边界切，本 crate 保证不切
//! 进 surrogate pair（BMP 外字符两个 UTF-16 code unit 视为整体）。

pub mod en;
pub mod error;
#[cfg(feature = "ja")]
pub mod ja;
pub mod tokenizer;
#[cfg(any(feature = "ja", test))]
mod util;

pub use error::{LangError, LangResult};
pub use tokenizer::{registry, Tokenizer};
