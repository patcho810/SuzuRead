//! Basic English word boundaries, without pretending to infer contextual POS or lemmas.
use crate::{LangResult, Tokenizer};
use srpkg_core::manifest::Token;
use unicode_normalization::char::is_combining_mark;

pub struct EnglishTokenizer;

impl Tokenizer for EnglishTokenizer {
    fn lang(&self) -> &'static str {
        "en"
    }
    fn id(&self) -> &'static str {
        "english-boundaries"
    }
    fn tokenize(&self, text: &str) -> LangResult<Vec<Token>> {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut result = Vec::new();
        let mut i = 0;
        let mut utf16 = 0;
        while i < chars.len() {
            if !chars[i].1.is_alphanumeric() {
                utf16 += chars[i].1.len_utf16();
                i += 1;
                continue;
            }
            let start = chars[i].0;
            let s = utf16;
            // Initialisms such as U.S. / e.g. are one selectable dictionary query.
            let mut initialism_end = i;
            while chars
                .get(initialism_end)
                .is_some_and(|(_, c)| c.is_ascii_alphabetic())
                && chars
                    .get(initialism_end + 1)
                    .is_some_and(|(_, c)| *c == '.')
            {
                initialism_end += 2;
            }
            let initialism = initialism_end - i >= 4;
            if initialism {
                utf16 += initialism_end - i;
                i = initialism_end;
            }
            while !initialism && i < chars.len() {
                let c = chars[i].1;
                let internal = matches!(c, '\'' | '’' | '-')
                    && i > 0
                    && (chars[i - 1].1.is_alphanumeric() || is_combining_mark(chars[i - 1].1))
                    && chars
                        .get(i + 1)
                        .is_some_and(|(_, next)| next.is_alphanumeric());
                if !c.is_alphanumeric() && !is_combining_mark(c) && !internal {
                    break;
                }
                utf16 += c.len_utf16();
                i += 1;
            }
            if chars.get(i).is_some_and(|(_, c)| *c == '.') {
                let end = chars[i].0;
                if ["mr", "mrs", "ms", "dr", "prof", "etc", "vs", "st"]
                    .contains(&text[start..end].to_ascii_lowercase().as_str())
                {
                    utf16 += 1;
                    i += 1;
                }
            }
            let end = chars.get(i).map_or(text.len(), |(byte, _)| *byte);
            result.push(Token {
                s: s as u32,
                e: utf16 as u32,
                surface: text[start..end].into(),
                phonetic: None,
                lemma: None,
                pos: None,
            });
        }
        Ok(result)
    }
}
