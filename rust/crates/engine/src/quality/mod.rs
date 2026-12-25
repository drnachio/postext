//! Editorial checks on the logical content and physical appearance of a
//! retained revision. No export or second composition is needed.
mod columns;
mod content;
mod furniture;
mod media;
mod overlap;
mod slices;
mod syntax;
pub use columns::{ColumnConcern, ColumnNotice};
pub use content::{ContentChange, ContentNotice, FaceSubstitution};
pub use furniture::FurnitureNotice;
pub use media::{MediaChange, MediaNotice, ResourceReview};
pub use overlap::{FrameEdge, Overlap, OverlapChange, OverlapNotice};
pub use slices::{SliceAxis, SliceNotice};
pub use syntax::{MarkupKind, MarkupNotice};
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
