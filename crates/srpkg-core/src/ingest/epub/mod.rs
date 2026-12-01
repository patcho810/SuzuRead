//! EPUB import.
//!
//! Phase 2a (this module so far): the resource layer — what may be read from an untrusted
//! EPUB and how links inside it resolve. Nothing here touches the disk or the network.
//! - [`archive`]: open the ZIP through [`crate::zip_safe::SafeZip`], locate the package
//!   document, tell DRM from font obfuscation, load stylesheets and their `@import`s.
//! - [`href`]: resolve links to entry names inside the package, never outside it.
//! - [`xml`]: read XML without DTDs or entity expansion.
//! - [`css`]: the leading `@import` rules of a stylesheet.
//!
//! Conversion to `.srpkg` (spine, navigation, CSS cascade, blocks) is phase 2b; see
//! `docs/plans/rich-format-import.md` §4.

pub mod archive;
pub mod css;
pub mod href;
pub mod xml;

pub use archive::EpubArchive;
