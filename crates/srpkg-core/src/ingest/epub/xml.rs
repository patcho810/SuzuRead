//! Reading EPUB XML files (container, OPF, NCX, encryption) without trusting them.
//!
//! `quick-xml` never loads a DTD and never expands entities other than the five built-in
//! ones and character references: a DOCTYPE is passed over, so external entities (XXE)
//! and entity bombs have nothing to act on — an unknown `&name;` in an attribute is an error.
//! Depth and element count are bounded.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::{Error, Result};

/// Deepest element nesting accepted.
pub const MAX_XML_DEPTH: usize = 256;
/// Most elements accepted in one XML file.
pub const MAX_XML_ELEMENTS: usize = 500_000;

/// A start (or empty) element: local name, attributes by local name, nesting depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    /// 0 for the root element.
    pub depth: usize,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn invalid(error: impl std::fmt::Display) -> Error {
    Error::Epub(format!("malformed XML: {error}"))
}

/// All elements in document order. Text content is not collected.
pub fn elements(bytes: &[u8]) -> Result<Vec<Element>> {
    let mut reader = Reader::from_reader(bytes);
    let mut buffer = Vec::new();
    let mut depth = 0usize;
    let mut found = Vec::new();
    loop {
        match reader.read_event_into(&mut buffer).map_err(invalid)? {
            Event::Start(start) => {
                found.push(element(&start, depth)?);
                depth += 1;
                if depth > MAX_XML_DEPTH {
                    return Err(Error::Epub(format!(
                        "XML nested deeper than {MAX_XML_DEPTH} levels"
                    )));
                }
            }
            Event::Empty(start) => found.push(element(&start, depth)?),
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Eof if depth > 0 => {
                return Err(Error::Epub("XML ends with unclosed elements".into()))
            }
            Event::Eof => break,
            // Text, comments, processing instructions and the DOCTYPE carry nothing we need.
            _ => {}
        }
        if found.len() > MAX_XML_ELEMENTS {
            return Err(Error::Epub(format!(
                "XML has more than {MAX_XML_ELEMENTS} elements"
            )));
        }
        buffer.clear();
    }
    Ok(found)
}

fn element(start: &BytesStart<'_>, depth: usize) -> Result<Element> {
    let name = String::from_utf8_lossy(start.local_name().as_ref()).into_owned();
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(invalid)?;
        let key = String::from_utf8_lossy(attribute.key.local_name().as_ref()).into_owned();
        let value = attribute.unescape_value().map_err(invalid)?.into_owned();
        attributes.push((key, value));
    }
    Ok(Element {
        name,
        attributes,
        depth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_elements_with_local_names_and_unescaped_values() {
        let found = elements(
            br#"<?xml version="1.0"?>
            <container xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
              <rootfiles><rootfile full-path="a&amp;b.opf" media-type="x"/></rootfiles>
            </container>"#,
        )
        .unwrap();
        let names: Vec<_> = found.iter().map(|e| (e.name.as_str(), e.depth)).collect();
        assert_eq!(names, [("container", 0), ("rootfiles", 1), ("rootfile", 2)]);
        assert_eq!(found[2].attr("full-path"), Some("a&b.opf"));
    }

    #[test]
    fn external_and_custom_entities_are_never_expanded() {
        // XXE: the entity would read a local file if it were expanded.
        let xxe = br#"<?xml version="1.0"?>
            <!DOCTYPE c [<!ENTITY xxe SYSTEM "file:///C:/Windows/win.ini">]>
            <c><rootfile full-path="&xxe;"/></c>"#;
        assert!(elements(xxe).is_err());
        // Entity bomb: references in text are never expanded, so nothing grows.
        let bomb = br#"<?xml version="1.0"?>
            <!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;&lol;&lol;&lol;">
              <!ENTITY lol3 "&lol2;&lol2;&lol2;&lol2;&lol2;">]>
            <lolz>&lol3;</lolz>"#;
        assert_eq!(elements(bomb).unwrap().len(), 1);
        // A DOCTYPE pointing at an external DTD is passed over (EPUB 2 NCX files have one).
        let ncx = br#"<?xml version="1.0"?>
            <!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd">
            <ncx/>"#;
        assert_eq!(elements(ncx).unwrap()[0].name, "ncx");
    }

    #[test]
    fn depth_and_size_are_bounded() {
        let deep = format!(
            "{}{}",
            "<a>".repeat(MAX_XML_DEPTH + 1),
            "</a>".repeat(MAX_XML_DEPTH + 1)
        );
        assert!(elements(deep.as_bytes()).is_err());
        let wide = format!("<r>{}</r>", "<a/>".repeat(MAX_XML_ELEMENTS + 1));
        assert!(elements(wide.as_bytes()).is_err());
        assert!(elements(b"<a><b></a>").is_err());
        assert!(elements(b"<a>").is_err());
        assert!(elements(b"<a><b/>").is_err());
    }
}
