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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_contractions_hyphens_and_utf16_offsets() {
        let text = "Don't stop—mother-in-law’s café!";
        let tokens = EnglishTokenizer.tokenize(text).unwrap();
        assert_eq!(
            tokens
                .iter()
                .map(|t| t.surface.as_str())
                .collect::<Vec<_>>(),
            ["Don't", "stop", "mother-in-law’s", "café"]
        );
        let utf16: Vec<_> = text.encode_utf16().collect();
        for token in tokens {
            assert_eq!(
                String::from_utf16(&utf16[token.s as usize..token.e as usize]).unwrap(),
                token.surface
            );
            assert!(token.lemma.is_none() && token.phonetic.is_none());
        }
    }
    #[test]
    fn punctuation_and_blank_input_do_not_become_words() {
        assert!(EnglishTokenizer.tokenize(" -- '' … ").unwrap().is_empty());
        assert_eq!(
            EnglishTokenizer
                .tokenize("Mr. Smith's U.S. book")
                .unwrap()
                .iter()
                .map(|t| t.surface.as_str())
                .collect::<Vec<_>>(),
            ["Mr.", "Smith's", "U.S.", "book"]
        );
    }

    #[test]
    fn preserves_decomposed_accents_and_initialisms_after_surrogates() {
        let text = "cafe\u{301} e.g. U.S.A. cats";
        let tokens = EnglishTokenizer.tokenize(text).unwrap();
        assert_eq!(
            tokens
                .iter()
                .map(|t| t.surface.as_str())
                .collect::<Vec<_>>(),
            ["cafe\u{301}", "e.g.", "U.S.A.", "cats"]
        );
        let utf16: Vec<_> = text.encode_utf16().collect();
        for t in tokens {
            assert_eq!(
                String::from_utf16(&utf16[t.s as usize..t.e as usize]).unwrap(),
                t.surface
            );
        }
    }
}
