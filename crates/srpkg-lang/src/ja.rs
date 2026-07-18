//! 日语分词器 —— 基于 Lindera + IPAdic，仅在 crate 的 `ja` feature 下编译。
//!
//! ## 职责边界
//!
//! 输入 `&str`（一句原文），输出 `Vec<srpkg_core::manifest::Token>`（对齐 spec 2.1）：
//! - `s` / `e`：句内 **UTF-16 code unit** 偏移（lindera 返回的是 UTF-8 字节偏移，本模块转换）
//! - `surface`：等于 `text[s..e]`（decode_utf16）
//! - `phonetic`：IPAdic feature[7]「読み」（片假名 → 平假名归一，对齐 samples 惯例）
//! - `lemma`：IPAdic feature[6]「基本形」，`*` 或空回退 `surface`
//! - `pos`：IPAdic feature[0]「品詞」大分类（"名詞" / "動詞" / …）
//!
//! IPAdic 每 token feature 数组 9 元素（见 <https://taku910.github.io/mecab/posid.html>）：
//! `[品詞, 品詞細分類1, 品詞細分類2, 品詞細分類3, 活用型, 活用形, 基本形, 読み, 発音]`
//! 未登録词（unknown）feature 可能只有若干占位（值为 `"UNK"`），此时读音/基本形字段缺失，
//! 分别回退到 `None` / `surface`。
//!
//! 词典不随 crate 内嵌，由调用方传入已安装的 Lindera 词典目录。

use std::path::Path;

use lindera::{DictionaryLoader, Mode, Tokenizer as LinderaTokenizer};

use srpkg_core::manifest::Token;

use crate::error::LangError;
use crate::tokenizer::Tokenizer;
use crate::util::{katakana_to_hiragana, utf8_to_utf16_offsets};

/// IPAdic feature 数组的字段下标（见模块头注）。
const FEAT_POS: usize = 0;
const FEAT_LEMMA: usize = 6;
const FEAT_READING: usize = 7;

/// 日语分词器。加载后的词典由实例持有，调用方可按安装版本缓存该实例。
pub struct JaLinderaTokenizer {
    tokenizer: LinderaTokenizer,
}

impl JaLinderaTokenizer {
    pub const ID: &'static str = "ja-lindera-ipadic";
    pub const LANG: &'static str = "ja";

    pub fn from_dictionary_dir(path: &Path) -> Result<Self, LangError> {
        let dictionary = DictionaryLoader::load_dictionary(path.to_path_buf())
            .map_err(|error| LangError::Init(error.to_string()))?;
        Ok(Self {
            tokenizer: LinderaTokenizer::new(dictionary, None, Mode::Normal),
        })
    }
}

impl Tokenizer for JaLinderaTokenizer {
    fn id(&self) -> &'static str {
        Self::ID
    }

    fn lang(&self) -> &'static str {
        Self::LANG
    }

    fn tokenize(&self, text: &str) -> Result<Vec<Token>, LangError> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }

        // 字节 → UTF-16 偏移映射：句首 & 每个字符边界。lindera 返回字节偏移，spec 要 UTF-16。
        let offsets = utf8_to_utf16_offsets(text);

        let lindera_tokens = self
            .tokenizer
            .tokenize(text)
            .map_err(|error| LangError::Tokenize(error.to_string()))?;

        let mut out = Vec::with_capacity(lindera_tokens.len());
        for mut tok in lindera_tokens {
            let byte_start = tok.byte_start;
            let byte_end = tok.byte_end;

            // 字节 → UTF-16：offsets[byte_i] 存该字节位置对应的 UTF-16 code unit 下标。
            // token 边界一定落在字符边界上（lindera 保证），故直接查表安全。
            let s = to_token_offset(utf16_at(&offsets, byte_start)?)?;
            let e = to_token_offset(utf16_at(&offsets, byte_end)?)?;
            if e <= s {
                // lindera 极少数情况下会给出空 token（如全角空格被切成 0 长）；跳过而不是抛错。
                continue;
            }

            let surface = tok.text.to_string();

            // get_details() 惰性读取 IPAdic feature；未知词返回单个 "UNK"。
            let details: Vec<String> = tok
                .get_details()
                .unwrap_or_default()
                .into_iter()
                .map(str::to_owned)
                .collect();
            let pos = pick(&details, FEAT_POS).filter(|v| v != "UNK");
            let lemma_raw = pick(&details, FEAT_LEMMA).filter(|v| v != "*" && v != "UNK");
            let reading_raw = pick(&details, FEAT_READING).filter(|v| v != "*" && v != "UNK");

            let lemma = lemma_raw.or_else(|| Some(surface.clone()));
            // 读音归一：IPAdic 里存片假名（"キョウ"），前端渲染 & samples 惯用平假名（"きょう"）。
            let phonetic = reading_raw.map(|r| katakana_to_hiragana(&r));

            out.push(Token {
                s,
                e,
                surface,
                phonetic,
                lemma,
                pos,
            });
        }

        Ok(out)
    }
}

/// 从 IPAdic feature 数组取第 `i` 位；越界返回 None。
fn pick(details: &[String], i: usize) -> Option<String> {
    details.get(i).cloned().filter(|s| !s.is_empty())
}

/// 按字节偏移查 UTF-16 code unit 下标；越界或非字符边界报错（后者理论上不发生，防御性）。
fn utf16_at(offsets: &[Option<usize>], byte_i: usize) -> Result<usize, LangError> {
    match offsets.get(byte_i) {
        Some(Some(v)) => Ok(*v),
        Some(None) => Err(LangError::Tokenize(format!(
            "token boundary at byte {byte_i} is not a char boundary (bug)"
        ))),
        None => Err(LangError::Tokenize(format!(
            "token boundary byte {byte_i} out of range"
        ))),
    }
}

fn to_token_offset(offset: usize) -> Result<u32, LangError> {
    u32::try_from(offset)
        .map_err(|_| LangError::Tokenize(format!("UTF-16 offset {offset} exceeds u32")))
}
