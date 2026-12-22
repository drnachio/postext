//! Resolution-independent display lists. A renderer may collect one page,
//! consume an event stream, or request only events touching a visible
//! rectangle. All positions are document pixels until the final transform.
mod equation;
pub use equation::{EquationInk, EquationPart};
mod data;
mod path;
pub use data::{PathError, parse_path_data};
mod qr;
mod stream;
pub use qr::QrInk;

use crate::{BlockId, FontFace, Glyph, GlyphRun, LineId, Location, PlacedLine, Point, Rect, Transform, vdt::Image};
pub use path::{Brush, GlyphCache, Path, PathElement, Winding, contours};
pub(crate) use path::{FramePaths, rounded};
pub use postext_shaping::PaintOutput;

/// Porter-Duff source-over is the default for an ordinary page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Blend {
    /// Source over destination.
    #[default]
    Normal,
    /// Multiply source and backdrop channels.
    Multiply,
    /// Inverse multiply.
    Screen,
    /// Use the source as an alpha mask for the destination.
    DestinationIn,
}

/// A named drawing scope. Consumers can keep tags, selection provenance
/// or debugging information without using text as a lookup key.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Owner<'a> {
    /// Physical page index.
    Page(usize),
    /// Clip to the artwork area of a sheet with cut lines enabled.
    Bleed,
    /// Crop and fold strokes. Use registration ink in a separation workflow.
    Registration,
    /// A logical block and its painted fragment.
    Fragment(BlockId, Location),
    /// A text line. Running furniture has no source line address.
    Line(Option<LineId>, &'a PlacedLine),
    /// One shaped pronunciation fragment. The index is in the parent
    /// line's [Line::readings](super::Line::readings). Its glyphs use their own clusters
    /// and never add caret stops to the base text.
    Reading(usize, &'a crate::Reading, &'a crate::ReadingRun),
    /// One inline box with its local origin at the top left. The nested
    /// drawing commands paint its exact appearance.
    Chip(&'a crate::Chip, &'a GlyphRun),
    /// An image owned by a primary cell at zero-based row and column.
    CellImage(usize, usize),
    /// A video poster or fallback, followed by its printable controls.
    Video(&'a Image),
    /// Controls in unmirrored poster-relative coordinates.
    VideoOverlay,
    /// Clip to the visible part of a cropped image.
    ImageCrop,
    /// An editorial element of a standalone section design. The index is
    /// the current decoration in the element's half-open range on this page.
    SectionElement(&'a crate::vdt::RunningElement, usize),
    /// Header, footer, rule or page ornament.
    Decoration,
}

/// Drawing state for a group of subsequent instructions. The transform
/// maps child coordinates to parent coordinates. The clip is applied in
/// child coordinates. Pop restores the complete enclosing state.
#[derive(Clone, Copy, Debug)]
pub struct Group<'a> {
    /// Semantic owner of this group.
    pub owner: Owner<'a>,
    /// Mapping to the containing group.
    pub transform: Transform,
    /// Optional rectangular clip.
    pub clip: Option<Rect>,
    /// Opacity of the isolated group in `0..=1`.
    pub opacity: f64,
    /// Compositing when the group ends.
    pub blend: Blend,
}
impl<'a> Group<'a> {
    /// A group with identity mapping and ordinary source-over painting.
    pub fn new(owner: Owner<'a>) -> Self {
        Self { owner, transform: Transform::IDENTITY, clip: None, opacity: 1.0, blend: Blend::Normal }
    }
}

/// A positioned OpenType run, referencing the original VDT buffers.
#[derive(Clone, Copy, Debug)]
pub struct Letters<'a> {
    /// The line's aligned origin in the current group.
    pub origin: Point,
    /// Glyph run identity, style, em size and direction.
    pub run: &'a GlyphRun,
    /// Font instance, including its variation axes.
    pub face: &'a FontFace,
    /// The run's exact glyph slice, in physical paint order.
    pub glyphs: &'a [Glyph],
    /// Logical text of this run.
    pub text: &'a str,
}
impl Letters<'_> {
    /// Map an outline in design units, with y up, to this group's
    /// drawing coordinates. Includes rotation, compression and offsets.
    pub fn placement(&self, glyph: &Glyph) -> Transform {
        self.run.placement(glyph, self.face.metrics().units_per_em).then(Transform::translation(self.origin))
    }
}

/// One drawing operation. Each Push has exactly one Pop in a complete
/// list. Image bytes stay deferred until a renderer resolves the image.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Command<'a> {
    /// Save drawing state, map coordinates, clip and start a group.
    Push(Group<'a>),
    /// Composite a group and restore the previous drawing state.
    Pop,
    /// Paint pre-shaped glyphs, without measuring text again.
    Glyphs(Letters<'a>),
    /// Paint a TeX formula in place of its text marker.
    Equation(EquationInk<'a>),
    /// Draw a vector primitive.
    Path(Path<'a>, Brush),
    /// One packed QR, positioned within its plate. Use
    /// [Command::expand_qr] for a vector-only backend.
    Qr(QrInk<'a>),
    /// Draw an image declared in the document.
    Image(&'a Image),
    /// An embedded scalable drawing and verbal alternative.
    Vector(Rect, &'a str, &'a str),
}

/// Commands for a whole page or a clipped region. The list borrows the
/// snapshot and does not copy text, font, outline or image buffers.
#[derive(Clone, Debug)]
pub struct DisplayList<'a> {
    /// Physical page number, zero-based.
    pub page: usize,
    /// Full sheet bounds.
    pub bounds: Rect,
    /// Visible portion of the sheet.
    pub visible: Option<Rect>,
    /// Stream in paint order.
    pub commands: Vec<Command<'a>>,
}

impl DisplayList<'_> {
    /// Replay on any fallible backend. A renderer may stop at any command.
    pub fn replay<E>(&self, mut visit: impl FnMut(Command<'_>) -> Result<(), E>) -> Result<(), E> {
        for &command in &self.commands {
            visit(command)?
        }
        Ok(())
    }
}

impl GlyphRun {
    /// Exact per-glyph design-space mapping, relative to the line origin.
    pub fn placement(&self, glyph: &Glyph, units_per_em: u16) -> Transform {
        let factor = self.size / f64::from(units_per_em.max(1));
        let scale = Transform::scale(self.scale.x * factor, -self.scale.y * factor);
        let turn = match self.rotation % 4 {
            1 => Transform([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]),
            2 => Transform::scale(-1.0, -1.0),
            3 => Transform([0.0, -1.0, 1.0, 0.0, 0.0, 0.0]),
            _ => Transform::IDENTITY,
        };
        scale.then(turn).then(Transform::translation(glyph.origin))
    }
}
