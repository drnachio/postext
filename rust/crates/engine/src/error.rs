use crate::SourceRange;
use serde_json::Value;
use std::{fmt, sync::Arc};

/// A native operation with a typed failure.
pub type Result<T> = std::result::Result<T, Error>;

/// Severity of an editorial diagnostic.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Severity {
    /// An informational observation.
    Info,
    /// Publication is possible, but the result needs review.
    Warning,
    /// A requested contract cannot be met.
    Error,
}

/// An editorial finding, distinct from a failure to load or compose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    /// Stable machine-readable name.
    pub code: &'static str,
    /// Significance to publication.
    pub severity: Severity,
    /// English description of the finding.
    pub message: String,
    /// Original text, where available.
    pub source: Option<SourceRange>,
    /// Zero-based physical page, where available.
    pub page: Option<usize>,
    /// What the message says, by name: the term, the style or the size it
    /// is about, under the names of the warnings of 1.x.
    pub details: Option<Arc<serde_json::Map<String, Value>>>,
}

impl Diagnostic {
    pub(crate) fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, severity: Severity::Warning, message: message.into(), source: None, page: None, details: None }
    }

    pub(crate) fn info(code: &'static str, message: impl Into<String>) -> Self {
        Self { severity: Severity::Info, ..Self::warning(code, message) }
    }

    /// Name one thing that the message is about.
    pub(crate) fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        Arc::make_mut(self.details.get_or_insert_default()).insert(key.into(), value.into());
        self
    }

    /// Attach the exact original source range of a finding.
    pub fn at(mut self, range: SourceRange) -> Self {
        self.source = Some(range);
        self
    }
}

/// Failures of the in-process API. No error implicitly selects a host or executable.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A caller stopped a pending operation. The last committed snapshot is unchanged.
    Cancelled,
    /// Out of bounds, reversed range or inside a scalar value.
    InvalidPosition,
    /// The edit belongs to an older document revision.
    StaleRevision,
    /// A project path is ambiguous or escapes the virtual root.
    InvalidPath(String),
    /// Malformed or ambiguous archive.
    Archive(String),
    /// Invalid preset or missing required field.
    Manifest(String),
    /// Unsupported input schema version.
    Version(String),
    /// Invalid configuration, with the offending field.
    Configuration(String),
    /// An operation exceeded a declared input or output budget.
    Limit(&'static str),
    /// File requested from the caller was unavailable.
    Resource(String),
    /// An ICC header, tag or transform is invalid.
    InvalidProfile(String),
    /// A face could not be decoded.
    InvalidFont(String),
    /// No font was supplied for the requested family.
    MissingFont(String),
    /// Invalid or impossible page geometry.
    Layout(String),
    /// An explicitly requested operation is unavailable.
    Unsupported(String),
    /// A publication cannot be written with the given data.
    Export(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("operation cancelled"),
            Self::InvalidPosition => f.write_str("invalid source position or range"),
            Self::StaleRevision => f.write_str("edit targets a stale revision"),
            Self::InvalidPath(s) => write!(f, "invalid project path {s:?}"),
            Self::Archive(s) => write!(f, "archive error: {s}"),
            Self::Manifest(s) => write!(f, "invalid preset.json: {s}"),
            Self::Version(s) => write!(f, "unsupported version: {s}"),
            Self::Configuration(s) => write!(f, "invalid setting: {s}"),
            Self::Limit(s) => write!(f, "limit exceeded: {s}"),
            Self::Resource(s) => write!(f, "resource unavailable: {s}"),
            Self::InvalidProfile(s) => write!(f, "invalid ICC profile: {s}"),
            Self::InvalidFont(s) => write!(f, "invalid font: {s}"),
            Self::MissingFont(s) => write!(f, "missing font family: {s}"),
            Self::Layout(s) => write!(f, "layout failed: {s}"),
            Self::Unsupported(s) => write!(f, "unsupported operation: {s}"),
            Self::Export(s) => write!(f, "export failed: {s}"),
        }
    }
}

impl std::error::Error for Error {}
