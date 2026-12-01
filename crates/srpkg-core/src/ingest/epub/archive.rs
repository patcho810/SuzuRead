//! An EPUB opened for reading: the safe ZIP, the package document's location, DRM checks
//! and stylesheet loading. Everything stays in memory; nothing is written anywhere.

use std::collections::{BTreeSet, HashSet};

use super::css::leading_imports;
use super::href::{self, HrefError};
use super::xml;
use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::zip_safe::SafeZip;

/// Font obfuscation algorithms. They only scramble embedded fonts; not DRM.
pub const IDPF_FONT_OBFUSCATION: &str = "http://www.idpf.org/2008/embedding";
pub const ADOBE_FONT_OBFUSCATION: &str = "http://ns.adobe.com/pdf/enc#RC";

/// Most stylesheets loaded for one document (links plus everything they import).
pub const MAX_STYLESHEETS: usize = 64;
/// Deepest `@import` chain followed.
pub const MAX_IMPORT_DEPTH: usize = 16;
/// Largest stylesheet read.
pub const MAX_STYLESHEET_BYTES: u64 = 2 * 1024 * 1024;

const FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "woff", "woff2"];

/// A stylesheet's text and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stylesheet {
    pub path: String,
    pub text: String,
}

/// A stylesheet that was skipped; the converter reports these for review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleProblem {
    /// The link leads outside the package (scheme, absolute path, `..` above the root).
    Unresolvable {
        from: String,
        href: String,
        reason: HrefError,
    },
    Missing {
        path: String,
    },
    /// The sheet imports itself, directly or through others.
    Cycle {
        path: String,
    },
    /// Imported only for other media (print, …).
    OtherMedia {
        from: String,
        href: String,
        media: String,
    },
}

pub struct EpubArchive {
    zip: SafeZip,
    package_document: String,
    obfuscated_fonts: BTreeSet<String>,
}

impl EpubArchive {
    pub fn open(bytes: Vec<u8>, limits: Limits) -> Result<Self> {
        let mut zip = SafeZip::open(bytes, limits)?;
        if let Some(mimetype) = zip.read_limited("mimetype", 256)? {
            if mimetype.trim_ascii() != b"application/epub+zip" {
                return Err(Error::Epub("mimetype is not application/epub+zip".into()));
            }
        }
        if zip.contains("META-INF/rights.xml") {
            return Err(Error::Drm("META-INF/rights.xml is present".into()));
        }
        let obfuscated_fonts = match zip.read("META-INF/encryption.xml")? {
            Some(encryption) => obfuscated_fonts(&encryption)?,
            None => BTreeSet::new(),
        };
        let container = zip
            .read("META-INF/container.xml")?
            .ok_or_else(|| Error::Epub("META-INF/container.xml is missing".into()))?;
        let package_document = package_document(&container)?;
        if !zip.contains(&package_document) {
            return Err(Error::Epub(format!(
                "package document `{package_document}` is missing"
            )));
        }
        Ok(Self {
            zip,
            package_document,
            obfuscated_fonts,
        })
    }

    /// Entry name of the OPF package document.
    pub fn package_document(&self) -> &str {
        &self.package_document
    }

    /// Fonts scrambled by font obfuscation; the converter ignores fonts anyway.
    pub fn is_obfuscated(&self, path: &str) -> bool {
        self.obfuscated_fonts.contains(path)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.zip.contains(path)
    }

    /// Read an entry by its resolved name. A missing entry is `Ok(None)`.
    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        self.zip.read(path)
    }

    /// The stylesheets that apply to a document, in cascade order: each sheet comes after
    /// everything it imports. `links` are the document's `<link rel=stylesheet>` targets,
    /// already resolved. Skipped sheets are reported, never followed outside the package.
    /// Exceeding a budget (sheet size, sheet count, import depth, or the archive's total)
    /// stops the load with an error.
    pub fn stylesheets(
        &mut self,
        links: &[String],
    ) -> Result<(Vec<Stylesheet>, Vec<StyleProblem>)> {
        let mut walk = Walk::default();
        for link in links {
            self.visit(link, &mut walk)?;
        }
        Ok((walk.sheets, walk.problems))
    }

    fn visit(&mut self, path: &str, walk: &mut Walk) -> Result<()> {
        if walk.stack.iter().any(|open| open == path) {
            walk.problems
                .push(StyleProblem::Cycle { path: path.into() });
            return Ok(());
        }
        if walk.done.contains(path) {
            return Ok(());
        }
        if walk.stack.len() >= MAX_IMPORT_DEPTH {
            return Err(Error::Epub(format!(
                "stylesheet imports nest deeper than {MAX_IMPORT_DEPTH} levels at `{path}`"
            )));
        }
        // Sheets being read count as well as finished ones: reserve the slot before reading.
        if walk.stack.len() + walk.done.len() >= MAX_STYLESHEETS {
            return Err(Error::Epub(format!(
                "more than {MAX_STYLESHEETS} stylesheets (at `{path}`)"
            )));
        }
        let Some(bytes) = self.zip.read_limited(path, MAX_STYLESHEET_BYTES)? else {
            walk.problems
                .push(StyleProblem::Missing { path: path.into() });
            return Ok(());
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        walk.stack.push(path.to_owned());
        for import in leading_imports(&text) {
            if !import.applies() {
                walk.problems.push(StyleProblem::OtherMedia {
                    from: path.into(),
                    href: import.href,
                    media: import.media,
                });
                continue;
            }
            match href::resolve(path, &import.href) {
                Ok(target) => self.visit(&target.path, walk)?,
                Err(reason) => walk.problems.push(StyleProblem::Unresolvable {
                    from: path.into(),
                    href: import.href,
                    reason,
                }),
            }
        }
        walk.stack.pop();
        walk.done.insert(path.to_owned());
        walk.sheets.push(Stylesheet {
            path: path.to_owned(),
            text,
        });
        Ok(())
    }
}

#[derive(Default)]
struct Walk {
    stack: Vec<String>,
    done: HashSet<String>,
    sheets: Vec<Stylesheet>,
    problems: Vec<StyleProblem>,
}

/// `container.xml` → the OPF entry name (the first OEBPS package rootfile).
fn package_document(container: &[u8]) -> Result<String> {
    let elements = xml::elements(container)?;
    let rootfiles: Vec<_> = elements.iter().filter(|e| e.name == "rootfile").collect();
    let rootfile = rootfiles
        .iter()
        .find(|e| e.attr("media-type") == Some("application/oebps-package+xml"))
        .or(rootfiles.first())
        .ok_or_else(|| Error::Epub("container.xml names no rootfile".into()))?;
    let full_path = rootfile
        .attr("full-path")
        .ok_or_else(|| Error::Epub("rootfile has no full-path".into()))?;
    href::resolve("", full_path)
        .map(|target| target.path)
        .map_err(|reason| Error::Epub(format!("rootfile `{full_path}`: {reason}")))
}

/// `encryption.xml` → the fonts scrambled by font obfuscation. Anything else encrypted —
/// another algorithm, or obfuscation applied to a non-font — means the book is DRM-protected.
fn obfuscated_fonts(encryption: &[u8]) -> Result<BTreeSet<String>> {
    struct Encrypted {
        depth: usize,
        algorithm: Option<String>,
        uri: Option<String>,
        /// The last direct child seen was `CipherData`.
        in_cipher_data: bool,
    }
    let mut entries: Vec<Encrypted> = Vec::new();
    let mut open = false;
    for element in xml::elements(encryption)? {
        // Elements come in document order: one at the record's depth or shallower means the
        // record's `EncryptedData` has closed, and nothing after it belongs to it.
        if open && entries.last().is_some_and(|e| element.depth <= e.depth) {
            open = false;
        }
        if element.name == "EncryptedData" {
            entries.push(Encrypted {
                depth: element.depth,
                algorithm: None,
                uri: None,
                in_cipher_data: false,
            });
            open = true;
            continue;
        }
        let Some(current) = entries.last_mut().filter(|_| open) else {
            continue;
        };
        // Only EncryptedData's own EncryptionMethod and CipherData/CipherReference count;
        // a key's method, or anything else nested deeper, does not.
        if element.depth == current.depth + 1 {
            current.in_cipher_data = element.name == "CipherData";
            if element.name == "EncryptionMethod" {
                current.algorithm = element.attr("Algorithm").map(str::to_owned);
            }
        } else if element.depth == current.depth + 2
            && current.in_cipher_data
            && element.name == "CipherReference"
        {
            current.uri = element.attr("URI").map(str::to_owned);
        }
    }
    let mut fonts = BTreeSet::new();
    for entry in entries {
        let algorithm = entry.algorithm.unwrap_or_default();
        if algorithm != IDPF_FONT_OBFUSCATION && algorithm != ADOBE_FONT_OBFUSCATION {
            return Err(Error::Drm(format!(
                "resources are encrypted with `{algorithm}`"
            )));
        }
        let uri = entry.uri.unwrap_or_default();
        let path = href::resolve("", &uri)
            .map_err(|reason| Error::Epub(format!("encryption.xml `{uri}`: {reason}")))?
            .path;
        let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        if !extension.is_some_and(|e| FONT_EXTENSIONS.contains(&e.as_str())) {
            return Err(Error::Drm(format!(
                "`{path}` is obfuscated but is not a font"
            )));
        }
        fonts.insert(path);
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip_safe::fixtures::zip;

    const CONTAINER: &[u8] = br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

    fn epub_with(extra: &[(&str, &[u8])], limits: Limits) -> Result<EpubArchive> {
        let mut entries: Vec<(&str, &[u8])> = vec![
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", b"<package/>"),
        ];
        for (name, bytes) in extra {
            match entries.iter_mut().find(|(n, _)| n == name) {
                Some(entry) => entry.1 = bytes,
                None => entries.push((name, bytes)),
            }
        }
        EpubArchive::open(zip(&entries), limits)
    }

    fn epub(extra: &[(&str, &[u8])]) -> Result<EpubArchive> {
        epub_with(extra, Limits::default())
    }

    fn encryption(algorithm: &str, uri: &str) -> Vec<u8> {
        format!(
            r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
                 xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="{algorithm}"/>
                <enc:CipherData><enc:CipherReference URI="{uri}"/></enc:CipherData>
              </enc:EncryptedData>
            </encryption>"#
        )
        .into_bytes()
    }

    #[test]
    fn opens_a_minimal_epub() {
        let archive = epub(&[]).unwrap();
        assert_eq!(archive.package_document(), "OEBPS/content.opf");
    }

    #[test]
    fn structural_errors() {
        assert!(matches!(
            epub(&[("mimetype", b"application/zip")]),
            Err(Error::Epub(_))
        ));
        let outside = br#"<container><rootfiles><rootfile full-path="../content.opf"/></rootfiles></container>"#;
        assert!(matches!(
            epub(&[("META-INF/container.xml", outside)]),
            Err(Error::Epub(_))
        ));
        let remote = br#"<container><rootfiles><rootfile full-path="http://x/content.opf"/></rootfiles></container>"#;
        assert!(matches!(
            epub(&[("META-INF/container.xml", remote)]),
            Err(Error::Epub(_))
        ));
        let missing = br#"<container><rootfiles><rootfile full-path="OEBPS/other.opf"/></rootfiles></container>"#;
        assert!(matches!(
            epub(&[("META-INF/container.xml", missing)]),
            Err(Error::Epub(_))
        ));
        let xxe = br#"<!DOCTYPE c [<!ENTITY p SYSTEM "file:///C:/Windows/win.ini">]>
            <container><rootfiles><rootfile full-path="&p;"/></rootfiles></container>"#;
        assert!(matches!(
            epub(&[("META-INF/container.xml", xxe)]),
            Err(Error::Epub(_))
        ));
        let entries: Vec<(&str, &[u8])> = vec![("mimetype", b"application/epub+zip")];
        assert!(EpubArchive::open(zip(&entries), Limits::default()).is_err());
    }

    #[test]
    fn hostile_archives_are_refused_before_reading() {
        assert!(epub(&[("../evil.xhtml", b"x")]).is_err());
        let tiny = Limits {
            max_entries: 3,
            ..Default::default()
        };
        let entries: Vec<(&str, &[u8])> = vec![
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", b"<package/>"),
            ("OEBPS/extra.xhtml", b"x"),
        ];
        assert!(matches!(
            EpubArchive::open(zip(&entries), tiny),
            Err(Error::TooManyEntries(3))
        ));
        let bomb = vec![b' '; 64 * 1024];
        let small = Limits {
            max_file_uncompressed: 4096,
            ..Default::default()
        };
        let entries: Vec<(&str, &[u8])> = vec![
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", &bomb),
            ("OEBPS/content.opf", b"<package/>"),
        ];
        assert!(matches!(
            EpubArchive::open(zip(&entries), small),
            Err(Error::EntryTooLarge { .. })
        ));
    }

    #[test]
    fn font_obfuscation_is_not_drm() {
        for algorithm in [IDPF_FONT_OBFUSCATION, ADOBE_FONT_OBFUSCATION] {
            let xml = encryption(algorithm, "OEBPS/Fonts/mincho.otf");
            let archive = epub(&[("META-INF/encryption.xml", &xml)]).unwrap();
            assert!(archive.is_obfuscated("OEBPS/Fonts/mincho.otf"));
        }
    }

    #[test]
    fn encrypted_content_is_drm() {
        let aes = encryption(
            "http://www.w3.org/2001/04/xmlenc#aes128-cbc",
            "OEBPS/Text/ch1.xhtml",
        );
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", &aes)]),
            Err(Error::Drm(_))
        ));
        // Obfuscation is only for fonts; applied to a chapter it hides the text.
        let text = encryption(IDPF_FONT_OBFUSCATION, "OEBPS/Text/ch1.xhtml");
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", &text)]),
            Err(Error::Drm(_))
        ));
        // A key's own method sits deeper and does not count as the data's algorithm.
        let keyed = br#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#"
              xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
                <ds:KeyInfo><enc:EncryptedKey>
                  <enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
                </enc:EncryptedKey></ds:KeyInfo>
                <enc:CipherData><enc:CipherReference URI="OEBPS/Fonts/a.otf"/></enc:CipherData>
              </enc:EncryptedData></encryption>"#;
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", keyed)]),
            Err(Error::Drm(_))
        ));
        assert!(matches!(
            epub(&[("META-INF/rights.xml", b"<rights/>")]),
            Err(Error::Drm(_))
        ));
    }

    fn sheets(files: &[(&str, &str)], links: &[&str]) -> (Vec<String>, Vec<StyleProblem>) {
        let extra: Vec<(&str, &[u8])> = files.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
        let mut archive = epub(&extra).unwrap();
        let links: Vec<String> = links.iter().map(|l| l.to_string()).collect();
        let (sheets, problems) = archive.stylesheets(&links).unwrap();
        (sheets.into_iter().map(|s| s.path).collect(), problems)
    }

    #[test]
    fn imports_come_first_and_cycles_are_cut() {
        let (order, problems) = sheets(
            &[
                (
                    "OEBPS/Styles/book.css",
                    "@import url(\"standard.css\"); p{}",
                ),
                ("OEBPS/Styles/standard.css", "@import \"book.css\"; body{}"),
            ],
            &["OEBPS/Styles/book.css"],
        );
        assert_eq!(
            order,
            ["OEBPS/Styles/standard.css", "OEBPS/Styles/book.css"]
        );
        assert_eq!(
            problems,
            [StyleProblem::Cycle {
                path: "OEBPS/Styles/book.css".into()
            }]
        );
        let (order, _) = sheets(
            &[("OEBPS/self.css", "@import 'self.css';")],
            &["OEBPS/self.css"],
        );
        assert_eq!(order, ["OEBPS/self.css"]);
    }

    #[test]
    fn shared_imports_load_once() {
        let (order, problems) = sheets(
            &[
                ("OEBPS/a.css", "@import 'b.css'; @import 'c.css';"),
                ("OEBPS/b.css", "@import 'd.css';"),
                ("OEBPS/c.css", "@import 'd.css';"),
                ("OEBPS/d.css", "p{}"),
            ],
            &["OEBPS/a.css"],
        );
        assert_eq!(
            order,
            ["OEBPS/d.css", "OEBPS/b.css", "OEBPS/c.css", "OEBPS/a.css"]
        );
        assert!(problems.is_empty());
    }

    #[test]
    fn imports_never_leave_the_package() {
        let (order, problems) = sheets(
            &[(
                "OEBPS/a.css",
                "@import url(http://example.com/x.css);\n@import '../../../etc/x.css';\n\
                 @import 'missing.css';\n@import 'print.css' print;",
            )],
            &["OEBPS/a.css"],
        );
        assert_eq!(order, ["OEBPS/a.css"]);
        assert!(matches!(
            &problems[0],
            StyleProblem::Unresolvable { reason: HrefError::External(s), .. } if s == "http"
        ));
        assert!(matches!(
            &problems[1],
            StyleProblem::Unresolvable {
                reason: HrefError::EscapesRoot,
                ..
            }
        ));
        assert!(
            matches!(&problems[2], StyleProblem::Missing { path } if path == "OEBPS/missing.css")
        );
        assert!(matches!(&problems[3], StyleProblem::OtherMedia { media, .. } if media == "print"));
    }

    #[test]
    fn import_depth_and_size_are_bounded() {
        let names: Vec<String> = (0..=MAX_IMPORT_DEPTH)
            .map(|i| format!("OEBPS/s{i}.css"))
            .collect();
        let texts: Vec<String> = (0..=MAX_IMPORT_DEPTH)
            .map(|i| format!("@import 's{}.css';", i + 1))
            .collect();
        let files: Vec<(&str, &[u8])> = names
            .iter()
            .zip(&texts)
            .map(|(n, t)| (n.as_str(), t.as_bytes()))
            .collect();
        let mut archive = epub(&files).unwrap();
        assert!(matches!(
            archive.stylesheets(&["OEBPS/s0.css".into()]),
            Err(Error::Epub(_))
        ));

        let huge = "p{}".repeat(MAX_STYLESHEET_BYTES as usize / 3 + 1);
        let mut archive = epub(&[("OEBPS/huge.css", huge.as_bytes())]).unwrap();
        assert!(matches!(
            archive.stylesheets(&["OEBPS/huge.css".into()]),
            Err(Error::EntryTooLarge { .. })
        ));
    }

    #[test]
    fn oversized_imports_cannot_inflate_past_the_total_budget() {
        // The reviewer's case: a small archive importing ten different sheets of 2 MiB + 1.
        let big = vec![b' '; MAX_STYLESHEET_BYTES as usize + 1];
        let names: Vec<String> = (0..10).map(|i| format!("OEBPS/big{i}.css")).collect();
        let main: String = names
            .iter()
            .map(|n| format!("@import '{}';", &n["OEBPS/".len()..]))
            .collect();
        let mut files: Vec<(&str, &[u8])> = vec![("OEBPS/main.css", main.as_bytes())];
        files.extend(names.iter().map(|n| (n.as_str(), &big[..])));
        let limits = Limits {
            max_total_uncompressed: 4 * 1024 * 1024,
            ..Default::default()
        };
        let mut archive = epub_with(&files, limits).unwrap();
        assert!(archive.stylesheets(&["OEBPS/main.css".into()]).is_err());
        assert!(archive.zip.total_read() <= 4 * 1024 * 1024 + MAX_STYLESHEET_BYTES + 1);
    }

    /// A main sheet importing `branches` sheets, the first `leaves` of which import one more.
    fn tree(branches: usize, leaves: usize) -> Result<(Vec<Stylesheet>, Vec<StyleProblem>)> {
        let mut files: Vec<(String, String)> = Vec::new();
        let mut main = String::new();
        for b in 0..branches {
            main.push_str(&format!("@import 'b{b}.css';"));
            let text = if b < leaves {
                files.push((format!("OEBPS/l{b}.css"), "p{}".into()));
                format!("@import 'l{b}.css';")
            } else {
                "p{}".into()
            };
            files.push((format!("OEBPS/b{b}.css"), text));
        }
        files.push(("OEBPS/main.css".into(), main));
        let entries: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, t)| (n.as_str(), t.as_bytes()))
            .collect();
        epub(&entries)?.stylesheets(&["OEBPS/main.css".into()])
    }

    #[test]
    fn sheet_count_includes_sheets_still_being_read() {
        // 1 + 32 + 31 = 64 sheets: allowed. One more leaf makes 65: refused.
        assert_eq!(tree(32, 31).unwrap().0.len(), MAX_STYLESHEETS);
        assert!(matches!(tree(32, 32), Err(Error::Epub(_))));
        // The reviewer's case: one sheet importing 64 others is 65 in all.
        assert!(matches!(tree(64, 0), Err(Error::Epub(_))));
        assert_eq!(tree(63, 0).unwrap().0.len(), MAX_STYLESHEETS);
    }

    #[test]
    fn encryption_records_end_where_their_element_ends() {
        // The reviewer's case: AES content, then a sibling holding a font-obfuscation pair.
        let sibling = br#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
                <enc:CipherData><enc:CipherReference URI="OEBPS/ch.xhtml"/></enc:CipherData>
              </enc:EncryptedData>
              <extra>
                <enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
                <enc:CipherData><enc:CipherReference URI="OEBPS/font.otf"/></enc:CipherData>
              </extra></encryption>"#;
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", sibling)]),
            Err(Error::Drm(_))
        ));
        // A reference outside CipherData does not count as the record's target.
        let stray = br#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
                <enc:CipherData><enc:CipherReference URI="OEBPS/ch.xhtml"/></enc:CipherData>
                <x><enc:CipherReference URI="OEBPS/font.otf"/></x>
              </enc:EncryptedData></encryption>"#;
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", stray)]),
            Err(Error::Drm(_))
        ));
        // Several records: each is judged alone.
        let fonts = br#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
                <enc:CipherData><enc:CipherReference URI="OEBPS/a.otf"/></enc:CipherData>
              </enc:EncryptedData>
              <enc:EncryptedData>
                <enc:EncryptionMethod Algorithm="http://ns.adobe.com/pdf/enc#RC"/>
                <enc:CipherData><enc:CipherReference URI="OEBPS/b.woff"/></enc:CipherData>
              </enc:EncryptedData></encryption>"#;
        let archive = epub(&[("META-INF/encryption.xml", fonts)]).unwrap();
        assert!(archive.is_obfuscated("OEBPS/a.otf") && archive.is_obfuscated("OEBPS/b.woff"));
        let mixed = String::from_utf8_lossy(fonts).replace(
            "http://ns.adobe.com/pdf/enc#RC",
            "http://www.w3.org/2001/04/xmlenc#aes256-cbc",
        );
        assert!(matches!(
            epub(&[("META-INF/encryption.xml", mixed.as_bytes())]),
            Err(Error::Drm(_))
        ));
    }
}
