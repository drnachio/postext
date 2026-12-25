//! Adobe InDesign Markup Language interchange. A [Package] borrows a
//! ZIP in memory and opens individual parts on demand. No package name,
//! URI, font or link triggers access to the filesystem or network.
mod archive;
pub use archive::{Archive, link_key};
pub mod design;
mod document;
pub use document::Document;
pub mod fonts;
pub mod format;
pub mod geometry;
pub mod import;
pub mod inspect;
pub mod order;
mod package;
pub mod resources;
pub mod spreads;
pub mod story;
pub mod write;
pub use write::{Layout, LineBreaks, Options, Spreads, TextMode, every_version};
pub mod xml;
use crate::CancellationToken;
pub use package::{MIMETYPE, Package};
use serde::Serialize;
use std::fmt;

/// Limits applied before or during package and XML processing.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum size of the original ZIP.
    pub max_archive_bytes: usize,
    /// Maximum declared expanded size and cumulative bytes read in one
    /// operation, including repeated references to the same part.
    pub max_total_bytes: usize,
    /// Maximum expanded bytes in one member.
    pub max_part_bytes: usize,
    /// Maximum number of entries including directories.
    pub max_parts: usize,
    /// Maximum XML nesting. The hard limit is 256.
    pub max_depth: usize,
    /// Aggregate count of XML elements, attributes, instructions and text nodes.
    pub max_nodes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 2 << 30,
            max_total_bytes: 2 << 30,
            max_part_bytes: 256 << 20,
            max_parts: 100_000,
            max_depth: 256,
            max_nodes: 2_000_000,
        }
    }
}

/// Stable IDML failure categories, with codes shared by the host adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Code {
    /// Invalid or unsupported ZIP container.
    NotZip,
    /// A valid ZIP without an IDML document.
    NotIdml,
    /// Native InDesign binary instead of its XML interchange format.
    Indd,
    /// Expanded bytes or logical structures exceed the budget.
    TooLarge,
    /// Too many archive entries.
    TooManyParts,
    /// Required document part is missing.
    MissingPart,
    /// Malformed part, invalid content or integrity failure.
    Malformed,
    /// A reference leaves the package.
    UnsafePath,
    /// The caller stopped the operation.
    Cancelled,
}

/// An IDML error with an optional package-relative location.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Error {
    /// Stable error category.
    pub code: Code,
    /// Diagnostic for the author or operator.
    pub message: String,
    /// Package member concerned, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}
impl Error {
    fn new(code: Code, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), part: None }
    }
    fn at(mut self, name: &str) -> Self {
        self.part = Some(name.chars().take(256).collect());
        self
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(part) = &self.part {
            write!(f, "{part}: ")?;
        }
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}

/// Result carrying the IDML-specific failure code and part.
pub type Result<T> = std::result::Result<T, Error>;

fn checkpoint(cancel: &CancellationToken) -> Result<()> {
    if cancel.is_cancelled() { Err(Error::new(Code::Cancelled, "IDML operation cancelled")) } else { Ok(()) }
}
/// A recoverable issue while reading an IDML package.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// Machine-readable reason, stable across translations.
    pub code: String,
    /// Operator-facing explanation.
    pub message: String,
    /// Member containing the problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

impl Warning {
    fn duplicate(kind: &str, key: &str, part: &str) -> Self {
        let name = key.chars().take(80).collect::<String>();
        Self {
            code: "duplicateId".into(),
            message: format!("{kind} {name} is written twice; the first one is kept"),
            part: Some(part.into()),
        }
    }
}
