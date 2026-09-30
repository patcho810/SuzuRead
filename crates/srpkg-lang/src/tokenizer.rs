//! 分词器 trait —— 打包侧与 App 侧共用的分词入口。
//!
//! 返回值直接是 `srpkg_core::manifest::Token`（spec 2.1 契约），偏移是 UTF-16 code unit，
//! 相对输入 `text`。实现者负责把自家的 byte offset / feature 字段翻译到 spec 契约上。
//!
//! 语言注册中心在 [`registry`]：`lookup(lang)` 按 BCP-47 主标签查（如 `"ja"` / `"zh"`）。
//! 启用 `ja` feature 时注册 `JaLinderaTokenizer`；其他语言 v0.2 再加。

use srpkg_core::manifest::Token;

use crate::error::LangResult;

/// 分词器 —— 把一段文本切成 `Token` 序列，偏移相对输入 `text`。
///
/// 契约：
/// - 返回的 tokens 按 `s` 升序、`s < e`、互不重叠（同 spec `validate::tokens_boundaries`）；
/// - `s` / `e` 是 **UTF-16 code unit** 下标，且必须落在字符边界（不切 surrogate pair）；
/// - `surface` 等于 `text` 在 `[s, e)` 上的切片（同一 UTF-16 契约下）；
/// - `phonetic`：语言相关的读音（日语用平假名；无读音时 `None`）；
/// - `lemma`：词典基本形，`*` 或未知时可回退 surface（实现者决定）；
/// - `pos`：粗粒度词性（如 `名詞` / `動詞`），无则 `None`。
///
/// 空白 / 标点等"非词"字符是否要产出 token 由实现者决定。当前实现选择跳过——保持
/// tokens 稀疏（`validate::tokens_boundaries` 不要求覆盖全 `text`），前端渲染时对未覆盖
/// 段落直接输出原字符。
pub trait Tokenizer: Send + Sync {
    /// 语言主标签（BCP-47 primary subtag），如 `"ja"`。
    fn lang(&self) -> &'static str;

    /// 实现标识（如 `"lindera-ipadic"`），供 UI / 日志展示。
    fn id(&self) -> &'static str;

    /// 分词。入参非空时返回按 `s` 升序、UTF-16 offset 的 token 列表。
    ///
    /// 空串或纯空白应返回空 vec（非错）；错误保留给"词典加载失败"等硬故障。
    fn tokenize(&self, text: &str) -> LangResult<Vec<Token>>;
}

/// 语言注册中心。目前静态；未来加插件时改成运行时 map。
pub mod registry {
    use std::path::Path;
    use std::sync::Arc;

    use super::Tokenizer;
    use crate::error::LangResult;

    /// 按 BCP-47 主标签查分词器。
    ///
    /// 输入宽松：`"ja"` / `"ja-JP"` / `"JA"` 都命中日语。未支持的语言返回 `None`——
    /// 上层可据此禁用 UI 按钮或走"不分词"路径。
    ///
    /// 用 `Arc<dyn Tokenizer>` 而非 `&'static dyn`：ja 实现内含 lazy 加载的词典（`OnceLock`），
    /// 天然可 clone/共享；将来加插件时也不必换签名。
    pub fn load(lang: &str, _dictionary_dir: &Path) -> LangResult<Option<Arc<dyn Tokenizer>>> {
        match primary_subtag(lang).as_str() {
            "en" => Ok(Some(Arc::new(crate::en::EnglishTokenizer))),
            #[cfg(feature = "ja")]
            "ja" => Ok(Some(Arc::new(
                crate::ja::JaLinderaTokenizer::from_dictionary_dir(_dictionary_dir)?,
            ))),
            _ => Ok(None),
        }
    }

    /// 是否内置了某语言的分词器（不加载词典，仅查表）。UI 灰化按钮用。
    pub fn is_supported(lang: &str) -> bool {
        primary_subtag(lang) == "en"
            || matches!(primary_subtag(lang).as_str(), "ja" if cfg!(feature = "ja"))
    }

    fn primary_subtag(lang: &str) -> String {
        lang.split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn support_check_normalizes_language_tags() {
            let expected = cfg!(feature = "ja");
            assert_eq!(is_supported("ja"), expected);
            assert_eq!(is_supported("JA"), expected);
            assert_eq!(is_supported("ja-JP"), expected);
            assert_eq!(is_supported("ja_JP"), expected);
            assert!(!is_supported("zh-CN"));
            assert!(!is_supported(""));
        }

        #[test]
        fn unsupported_language_does_not_touch_dictionary_path() {
            assert!(load("zh", Path::new("missing")).unwrap().is_none());
        }
    }
}
