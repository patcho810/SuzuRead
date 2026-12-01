//! Links inside an EPUB (OPF items, XHTML `href`/`src`, CSS `url()`/`@import`,
//! `encryption.xml` URIs) resolved to package entry names — never to anything outside.
//!
//! Rules: the link is relative to the file that contains it; the `#fragment` is split off;
//! `?query` is dropped; the path is percent-decoded exactly once; `..` is resolved inside a
//! virtual package root and may not climb above it; anything with a scheme (`http:`,
//! `file:`, `data:`, `javascript:` …) or an absolute path is refused. The result must still
//! pass [`sanitize_entry_name`].

use percent_encoding::percent_decode_str;

use crate::zip_safe::sanitize_entry_name;

/// A link resolved to an entry name in the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Href {
    pub path: String,
    pub fragment: Option<String>,
}

/// Why a link does not lead to an entry of this package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HrefError {
    /// Has a scheme (lower-cased here); such resources are never fetched.
    External(String),
    /// `/x` or `//host/x`.
    Absolute,
    /// `..` climbs above the package root.
    EscapesRoot,
    /// Not valid percent-encoded UTF-8, or a name no package entry could have.
    Invalid,
}

impl std::fmt::Display for HrefError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::External(scheme) => write!(f, "external `{scheme}:` link"),
            Self::Absolute => f.write_str("absolute path"),
            Self::EscapesRoot => f.write_str("path leaves the package"),
            Self::Invalid => f.write_str("invalid path"),
        }
    }
}

/// Resolve `href` as written in the entry `base` (e.g. `OEBPS/Text/ch1.xhtml`).
/// Pass `""` as `base` for links relative to the package root (`container.xml`, `encryption.xml`).
pub fn resolve(base: &str, href: &str) -> Result<Href, HrefError> {
    let href = href.trim_matches(|c: char| c.is_ascii_whitespace());
    let (rest, fragment) = match href.split_once('#') {
        Some((path, fragment)) => (path, Some(fragment)),
        None => (href, None),
    };
    let rest = rest.split_once('?').map_or(rest, |(path, _)| path);
    let fragment = fragment
        .map(decode)
        .transpose()?
        .filter(|fragment| !fragment.is_empty());
    if rest.is_empty() {
        // `#id`: a place in the same document.
        return Ok(Href {
            path: base.to_owned(),
            fragment,
        });
    }
    if let Some(scheme) = scheme(rest) {
        return Err(HrefError::External(scheme.to_ascii_lowercase()));
    }
    if rest.starts_with('/') || rest.starts_with('\\') {
        return Err(HrefError::Absolute);
    }
    let decoded = decode(rest)?;
    if decoded.starts_with('/') {
        return Err(HrefError::Absolute);
    }
    if decoded.contains('\\') {
        return Err(HrefError::Invalid);
    }
    let mut segments: Vec<&str> = base
        .rsplit_once('/')
        .map_or_else(Vec::new, |(dir, _)| dir.split('/').collect());
    for segment in decoded.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(HrefError::EscapesRoot);
                }
            }
            name => segments.push(name),
        }
    }
    let path = segments.join("/");
    sanitize_entry_name(&path).map_err(|_| HrefError::Invalid)?;
    Ok(Href { path, fragment })
}

/// `scheme:` as in RFC 3986 (a letter, then letters, digits, `+`, `-`, `.`), before any `/`.
fn scheme(text: &str) -> Option<&str> {
    let (scheme, _) = text.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next()?.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some(scheme)
}

fn decode(text: &str) -> Result<String, HrefError> {
    percent_decode_str(text)
        .decode_utf8()
        .map(|decoded| decoded.into_owned())
        .map_err(|_| HrefError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAPTER: &str = "OEBPS/Text/ch1.xhtml";

    fn path(href: &str) -> Result<String, HrefError> {
        resolve(CHAPTER, href).map(|resolved| resolved.path)
    }

    #[test]
    fn relative_links_resolve_inside_the_package() {
        assert_eq!(path("ch2.xhtml").unwrap(), "OEBPS/Text/ch2.xhtml");
        assert_eq!(path("../Images/p1.jpg").unwrap(), "OEBPS/Images/p1.jpg");
        assert_eq!(
            path("./../Styles/./book.css").unwrap(),
            "OEBPS/Styles/book.css"
        );
        assert_eq!(path("../../META-INF/x.xml").unwrap(), "META-INF/x.xml");
        assert_eq!(
            resolve("", "OEBPS/content.opf").unwrap().path,
            "OEBPS/content.opf"
        );
    }

    #[test]
    fn fragments_and_queries() {
        let resolved = resolve(CHAPTER, "notes.xhtml#fn%E2%80%931").unwrap();
        assert_eq!(resolved.path, "OEBPS/Text/notes.xhtml");
        assert_eq!(resolved.fragment.as_deref(), Some("fn\u{2013}1"));
        let local = resolve(CHAPTER, "#p3").unwrap();
        assert_eq!(
            (local.path.as_str(), local.fragment.as_deref()),
            (CHAPTER, Some("p3"))
        );
        assert_eq!(path("a.css?v=2").unwrap(), "OEBPS/Text/a.css");
    }

    #[test]
    fn percent_decoding_happens_once() {
        assert_eq!(path("a%20b.xhtml").unwrap(), "OEBPS/Text/a b.xhtml");
        assert_eq!(path("%E5%9B%B3.png").unwrap(), "OEBPS/Text/\u{56f3}.png");
        // A literal "%25" decodes to "%" once and stays that way.
        assert_eq!(path("100%2541.png").unwrap(), "OEBPS/Text/100%41.png");
        assert_eq!(path("%FF.png"), Err(HrefError::Invalid));
    }

    #[test]
    fn links_cannot_leave_the_package() {
        assert_eq!(path("../../../x"), Err(HrefError::EscapesRoot));
        assert_eq!(path("%2e%2e/%2e%2e/%2e%2e/x"), Err(HrefError::EscapesRoot));
        assert_eq!(path("..%2F..%2F..%2Fx"), Err(HrefError::EscapesRoot));
        assert_eq!(path("/etc/passwd"), Err(HrefError::Absolute));
        assert_eq!(path("//host/share/x.css"), Err(HrefError::Absolute));
        assert_eq!(path("%2Fx.css"), Err(HrefError::Absolute));
        assert_eq!(path("\\\\host\\x"), Err(HrefError::Absolute));
        assert_eq!(path("a%5C..%5C..%5Cx"), Err(HrefError::Invalid));
        assert_eq!(path("a%00b.png"), Err(HrefError::Invalid));
    }

    #[test]
    fn schemes_are_never_followed() {
        for (href, scheme) in [
            ("http://example.com/x.css", "http"),
            ("HTTPS://example.com/x.css", "https"),
            ("file:///etc/passwd", "file"),
            ("data:image/png;base64,AAAA", "data"),
            ("javascript:alert(1)", "javascript"),
            ("C:\\Windows\\x.dll", "c"),
        ] {
            assert_eq!(
                path(href),
                Err(HrefError::External(scheme.into())),
                "{href}"
            );
        }
        // A colon after a slash is part of a relative path, not a scheme.
        assert_eq!(path("a/b:c.xhtml").unwrap(), "OEBPS/Text/a/b:c.xhtml");
    }
}
