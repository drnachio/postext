//! Editorial checks on the logical content and physical appearance of a
//! retained revision. No export or second composition is needed.
mod columns;
mod comics;
mod content;
mod contents;
mod designs;
mod exercises;
mod findings;
mod formulas;
mod furniture;
mod glyphs;
mod interlinear;
mod lines;
mod marks;
mod media;
mod names;
mod openings;
mod overlap;
mod overlays;
mod slices;
mod spacing;
mod syntax;
mod typed;
mod versions;
mod vowels;
mod wording;
mod written;
pub use columns::{ColumnConcern, ColumnNotice};
pub use comics::{ComicConcern, ComicNotice};
pub use content::{ContentChange, ContentNotice, FaceSubstitution};
pub use contents::ContentsNotice;
pub use designs::DesignTextNotice;
pub use exercises::{ExerciseConcern, ExerciseNotice};
pub use findings::Finding;
pub use formulas::{FormulaNotice, FormulaProblem};
pub use furniture::FurnitureNotice;
pub use glyphs::MissingCharacters;
pub use interlinear::{InterlinearKind, InterlinearNotice};
pub use lines::{LineFault, LineNotice};
pub use marks::{MarkNotice, MarkProblem};
pub use media::{MediaChange, MediaNotice, ResourceReview};
pub use names::{NameNotice, NameProblem};
pub use openings::{HeadingCut, OpeningConcern, OpeningNotice};
pub use overlap::{FrameEdge, Overlap, OverlapChange, OverlapNotice};
pub use overlays::{OverlayConcern, OverlayNotice, OverlayRegion, PlacedOverlay};
pub(crate) use slices::clamped;
pub use slices::{SliceAxis, SliceNotice};
pub use spacing::{SpacingConcern, SpacingNotice};
pub use syntax::{MarkupKind, MarkupNotice};
pub use versions::{ConditionNotice, ConditionProblem};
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
