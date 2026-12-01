//! The `@import` rules at the head of a stylesheet. CSS only honours `@import` before any
//! other rule (after an optional `@charset`), so only that prefix is scanned. Parsing the
//! rest of the stylesheet is the converter's job (phase 2b).

/// One `@import`: the link as written and its media query text (empty when none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub href: String,
    pub media: String,
}

impl Import {
    /// Unconditional, `all` or `screen` imports apply; other media (print, …) do not.
    pub fn applies(&self) -> bool {
        let media = self.media.trim();
        media.is_empty()
            || media.split(',').any(|query| {
                let query = query.trim();
                query.eq_ignore_ascii_case("all") || query.eq_ignore_ascii_case("screen")
            })
    }
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => {
                out.push(' ');
                rest = &rest[start + 2 + end + 2..];
            }
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// `url(x)`, `url("x")` or `"x"`, followed by an optional media list.
fn import_target(body: &str) -> Option<Import> {
    let (href, after) = if starts_with_ignore_case(body, "url(") {
        let close = body.find(')')?;
        let inner = body[4..close].trim();
        let inner = inner
            .strip_prefix(['"', '\''])
            .and_then(|s| s.strip_suffix(['"', '\'']))
            .unwrap_or(inner);
        (inner.to_owned(), &body[close + 1..])
    } else {
        let quote = body.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let end = body[1..].find(quote)? + 1;
        (body[1..end].to_owned(), &body[end + 1..])
    };
    Some(Import {
        href,
        media: after.trim().to_owned(),
    })
}

/// The stylesheet's leading `@import` rules, in order.
pub fn leading_imports(css: &str) -> Vec<Import> {
    let text = strip_comments(css.trim_start_matches('\u{feff}'));
    let mut rest = text.as_str();
    let mut imports = Vec::new();
    loop {
        rest = rest.trim_start();
        let is_charset = starts_with_ignore_case(rest, "@charset");
        if !is_charset && !starts_with_ignore_case(rest, "@import") {
            break;
        }
        let end = rest.find(';').unwrap_or(rest.len());
        if !is_charset {
            if let Some(import) = import_target(rest["@import".len()..end].trim()) {
                imports.push(import);
            }
        }
        rest = rest.get(end + 1..).unwrap_or("");
    }
    imports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_leading_import_rules() {
        let css = "\u{feff}@charset \"utf-8\";\n/* style-standard first */\n\
                   @import url(\"style-standard.css\");\n@IMPORT 'b.css' screen;\n\
                   @import url(c.css) print;\n@import url( d.css );\n\
                   p { margin: 0 }\n@import \"late.css\";";
        let imports = leading_imports(css);
        let hrefs: Vec<_> = imports.iter().map(|i| i.href.as_str()).collect();
        assert_eq!(hrefs, ["style-standard.css", "b.css", "c.css", "d.css"]);
        let applies: Vec<_> = imports.iter().map(Import::applies).collect();
        assert_eq!(applies, [true, true, false, true]);
    }

    #[test]
    fn tolerates_broken_input() {
        assert!(leading_imports("@import").is_empty());
        assert!(leading_imports("@import url(unclosed").is_empty());
        assert!(leading_imports("/* unclosed comment @import 'x.css';").is_empty());
        assert!(leading_imports("").is_empty());
    }
}
