//! 分句 —— 把段落文本切成句，供打包侧生成句层。
//!
//! 分句 ≠ 分词：这里只做**标点扫描**，不需要词典 / 语法模型。规则覆盖：
//! - CJK 句末标点：`。！？…‥`（及全角 `！？`）。
//! - 拉丁句末标点：`. ! ?`，但避开缩写（`Mr.`）、小数（`3.14`）、省略号（`...`）。
//! - **引号 / 括号深度跟踪**：位于引号（`「」『』（）"` 等）内部的终止符不算句界，
//!   以免把「引用的话本身带句号、外层句子仍在继续」错切开（如 `「おはよう。」と言った。`）。
//! - 终止符后紧跟的右引号 / 右括号粘到**前句**句尾。
//! - 连续终止符（`?!`、`！？`、`……`）算一次句界，不切成多句。
//!
//! 产出的每句会 `trim` 掉首尾空白（句间空白不进任何一句）。空输入 / 纯空白返回空 `Vec`。
//! token 偏移在句层是**句内相对**的，因此分句必须在生成 token 之前完成。

/// 句末终止符（拉丁 `.` 另行特判，不在此集合）。
fn is_terminator(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '!' | '?' | '…' | '‥' | '．')
}

/// 终止符后可粘到前句句尾的右侧闭合符（引号 / 括号）。
fn is_closing(c: char) -> bool {
    matches!(
        c,
        '」' | '』' | '”' | '’' | '"' | '\'' | ')' | '）' | ']' | '】' | '}' | '》' | '〉'
    )
}

/// 有方向的左开引号 / 括号（`depth += 1`）。
fn is_open_bracket(c: char) -> bool {
    matches!(
        c,
        '「' | '『' | '“' | '‘' | '（' | '(' | '【' | '《' | '〈' | '[' | '{'
    )
}

/// 有方向的右闭引号 / 括号（`depth -= 1`）。直/弯 ASCII 引号无方向，不参与深度。
fn is_close_bracket(c: char) -> bool {
    matches!(
        c,
        '」' | '』' | '”' | '’' | '）' | ')' | '】' | '》' | '〉' | ']' | '}'
    )
}

/// 已知英文缩写（小写比对，不含结尾的 `.`）。命中则其后的 `.` 不作句界。
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "vs", "etc", "e.g", "i.e", "no", "vol", "jan", "feb",
    "mar", "apr", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec",
];

/// 把段落文本切成句。见模块级文档。
pub fn split_sentences(text: &str) -> Vec<String> {
    split_sentences_impl(text, true)
}

/// Import needs lossless text: concatenating the returned sentences restores the source line.
/// Whitespace-only input still has no sentence; trailing whitespace belongs to the last one.
pub fn split_sentences_preserving_whitespace(text: &str) -> Vec<String> {
    split_sentences_impl(text, false)
}

fn split_sentences_impl(text: &str, trim: bool) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut sentences = Vec::new();
    let mut start = 0usize; // 当前句起点（chars 下标）
    let mut i = 0usize;
    let mut depth = 0i32; // 引号 / 括号嵌套深度；>0 时终止符不作句界

    while i < n {
        let c = chars[i];

        // 维护括号深度。右括号不下溢到负，避免不匹配的闭合符搅乱后续判断。
        if is_open_bracket(c) {
            depth += 1;
        } else if is_close_bracket(c) && depth > 0 {
            depth -= 1;
        }

        let is_boundary = depth == 0
            && if c == '.' {
                is_latin_dot_boundary(&chars, i)
            } else {
                is_terminator(c)
            };

        if !is_boundary {
            i += 1;
            continue;
        }

        // 吞掉连续的终止符（?!、……、！？ 等算一次句界）。
        let mut end = i + 1;
        while end < n && (chars[end] == '.' || is_terminator(chars[end])) {
            end += 1;
        }
        // 吞掉紧跟的右引号 / 右括号，粘到前句。
        while end < n && is_closing(chars[end]) {
            end += 1;
        }

        let piece: String = chars[start..end].iter().collect();
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            sentences.push(if trim { trimmed.to_string() } else { piece });
        }
        start = end;
        i = end;
    }

    // 收尾：末句可能没有终止符（段落不以标点结束）。
    if start < n {
        let piece: String = chars[start..n].iter().collect();
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            sentences.push(if trim { trimmed.to_string() } else { piece });
        } else if !trim {
            if let Some(last) = sentences.last_mut() {
                last.push_str(&piece);
            }
        }
    }

    sentences
}

/// 判断拉丁 `.`（下标 `i`）是否为句界，避开小数 / 缩写 / 省略号。
fn is_latin_dot_boundary(chars: &[char], i: usize) -> bool {
    let prev = if i > 0 { Some(chars[i - 1]) } else { None };
    let next = chars.get(i + 1).copied();

    // 小数：数字.数字（3.14）。
    if let (Some(p), Some(nx)) = (prev, next) {
        if p.is_ascii_digit() && nx.is_ascii_digit() {
            return false;
        }
    }

    // 省略号 `...`：由吞连续终止符逻辑统一处理，这里让第一个 `.` 成界即可，
    // 但若 `.` 前是字母且后面紧跟 `.`，先不在此处判界，交给整体（少数误判可接受）。

    // 缩写：向前取连续的字母序列，小写化后比对已知缩写表。
    if prev.map(|p| p.is_alphabetic()).unwrap_or(false) {
        let mut j = i;
        while j > 0 && chars[j - 1].is_alphabetic() {
            j -= 1;
        }
        let word: String = chars[j..i].iter().collect::<String>().to_lowercase();
        if ABBREVIATIONS.contains(&word.as_str()) {
            return false;
        }
        // 单个大写字母 + 点（首字母缩写，如 "J." in "J. K."）。
        if word.chars().count() == 1 {
            return false;
        }
    }

    // 句末的 `.` 后应为空白 / 字符串结束 / 右引号，才算句界；
    // 若后面直接跟字母（如 URL、文件名），不算句界。
    match next {
        None => true,
        Some(nx) => nx.is_whitespace() || is_closing(nx) || is_terminator(nx) || nx == '.',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_japanese_by_maru() {
        let s = split_sentences("むかし王子さまがいました。かれは星に住んでいました。");
        assert_eq!(
            s,
            vec!["むかし王子さまがいました。", "かれは星に住んでいました。"]
        );
    }

    #[test]
    fn glues_closing_quote_to_sentence() {
        let s = split_sentences("「おはよう。」と言った。");
        assert_eq!(s, vec!["「おはよう。」と言った。"]);
    }

    #[test]
    fn keeps_quoted_sentence_with_trailing_bracket() {
        let s = split_sentences("かれは「またね」と言った。そして去った。");
        assert_eq!(s, vec!["かれは「またね」と言った。", "そして去った。"]);
    }

    #[test]
    fn collapses_consecutive_terminators() {
        let s = split_sentences("本当に？！すごい。");
        assert_eq!(s, vec!["本当に？！", "すごい。"]);
    }

    #[test]
    fn ellipsis_is_single_boundary() {
        let s = split_sentences("そして……終わった。");
        assert_eq!(s, vec!["そして……", "終わった。"]);
    }

    #[test]
    fn splits_english_sentences() {
        let s = split_sentences("Hello world. This is a test.");
        assert_eq!(s, vec!["Hello world.", "This is a test."]);
    }

    #[test]
    fn does_not_split_on_abbreviation() {
        let s = split_sentences("Mr. Smith went home. He slept.");
        assert_eq!(s, vec!["Mr. Smith went home.", "He slept."]);
    }

    #[test]
    fn does_not_split_on_decimal() {
        let s = split_sentences("Pi is about 3.14 today. Yes.");
        assert_eq!(s, vec!["Pi is about 3.14 today.", "Yes."]);
    }

    #[test]
    fn trailing_text_without_terminator() {
        let s = split_sentences("これは最後の文");
        assert_eq!(s, vec!["これは最後の文"]);
    }

    #[test]
    fn empty_and_whitespace() {
        assert!(split_sentences("").is_empty());
        assert!(split_sentences("   \n  ").is_empty());
    }

    #[test]
    fn question_exclaim_english() {
        let s = split_sentences("Really? Yes! Great.");
        assert_eq!(s, vec!["Really?", "Yes!", "Great."]);
    }
}
