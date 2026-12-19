//! In-process Postext. All text positions refer to the unmodified chapter
//! source. Resource access is explicit and composition never starts a process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod error;
pub mod markup;
mod project;
mod sequence;
mod source;

pub use error::{Diagnostic, Error, Result, Severity};
pub use markup::{Block, BlockId, BlockKind, Inline, ParsedChapter, Parser};
pub use project::{
    CONFIG_VERSION, Chapter, Document, FontVariant, Limits, OpenOptions, Resource, ResourceProvider, merge_config,
};
pub use serde_json::Value as Setting;
pub use source::{Offset, Position, Source, SourceRange};
