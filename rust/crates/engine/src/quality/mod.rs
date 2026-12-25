//! Editorial checks on the logical content and physical appearance of a
//! retained revision. No export or second composition is needed.
mod columns;
mod content;
mod contents;
mod designs;
mod findings;
mod formulas;
mod furniture;
mod glyphs;
mod lines;
mod media;
mod names;
mod overlap;
mod slices;
mod syntax;
mod vowels;
mod wording;
mod written;
pub use columns::{ColumnConcern, ColumnNotice};
pub use content::{ContentChange, ContentNotice, FaceSubstitution};
pub use contents::ContentsNotice;
pub use designs::DesignTextNotice;
pub use findings::Finding;
pub use formulas::{FormulaNotice, FormulaProblem};
pub use furniture::FurnitureNotice;
pub use glyphs::MissingCharacters;
pub use lines::{LineFault, LineNotice};
pub use media::{MediaChange, MediaNotice, ResourceReview};
pub use names::{NameNotice, NameProblem};
pub use overlap::{FrameEdge, Overlap, OverlapChange, OverlapNotice};
pub(crate) use slices::clamped;
pub use slices::{SliceAxis, SliceNotice};
pub use syntax::{MarkupKind, MarkupNotice};
pub use vowels::VowelNotice;
pub use wording::describe;
pub use written::{Written, WrittenNotice};
mod contrast;
#[cfg(feature = "publication")]
pub(crate) use contrast::luminance;
pub use contrast::{
    AcceptedContrast, ContrastIssue, ContrastLevel, ContrastMedia, ContrastOptions, ContrastPair, ContrastProblem,
    ContrastReport, Reversal, screen_contrast,
};
pub(crate) mod running;
pub use running::{RunningFontIssue, RunningFontProblem};
mod reading;
mod refs;
mod review;
pub use reading::{Interruption, ReadingOrderIssue};
pub use refs::{ReferenceIssue, ReferenceProblem};
pub use review::{Review, ReviewOptions};
