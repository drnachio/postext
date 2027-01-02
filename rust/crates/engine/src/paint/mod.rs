//! Resolution-independent display lists. A renderer may collect one page,
//! consume an event stream, or request only events touching a visible
//! rectangle. All positions are document pixels until the final transform.
pub(crate) mod boxes;
mod equation;
pub use equation::{EquationInk, EquationPart};
mod data;
pub(crate) mod dots;
pub(crate) mod letter;
pub(crate) mod outline;
mod path;
pub use data::{PathError, parse_path_data};
mod qr;
mod shape;
mod stream;
pub use qr::QrInk;
#[cfg(feature = "publication")]
pub(crate) use shape::settled;
pub use shape::{Cap, Effect, Gradient, GradientLine, GradientStop, Ink, Join, Pen, Shape};
pub(crate) use shape::{area, faded};

use crate::{BlockId, FontFace, Glyph, GlyphRun, LineId, Location, PlacedLine, Point, Rect, Transform, vdt::Image};
pub use path::{Brush, GlyphCache, Path, PathElement, Winding, contours};
pub(crate) use path::{FramePaths, Rule, circle, rounded};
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
    /// Multiply the dark places and screen the light ones.
    Overlay,
    /// Keep the darker channel.
    Darken,
    /// Keep the lighter channel.
    Lighten,
    /// Lighten the backdrop to reflect the source.
    ColorDodge,
    /// Darken the backdrop to reflect the source.
    ColorBurn,
    /// Overlay with the source and the backdrop exchanged.
    HardLight,
    /// A softer hard light.
    SoftLight,
    /// Distance between the channels.
    Difference,
    /// Difference with less contrast.
    Exclusion,
    /// Hue of the source, saturation and luminosity of the backdrop.
    Hue,
    /// Saturation of the source.
    Saturation,
    /// Hue and saturation of the source.
    Color,
    /// Luminosity of the source.
    Luminosity,
    /// Use the source as an alpha mask for the destination.
    DestinationIn,
}

impl Blend {
    /// The CSS name of a mode for artwork. Masks have none.
    pub fn css(self) -> Option<&'static str> {
        use Blend::*;
        Some(match self {
            Normal => "normal",
            Multiply => "multiply",
            Screen => "screen",
            Overlay => "overlay",
            Darken => "darken",
            Lighten => "lighten",
            ColorDodge => "color-dodge",
            ColorBurn => "color-burn",
            HardLight => "hard-light",
            SoftLight => "soft-light",
            Difference => "difference",
            Exclusion => "exclusion",
            Hue => "hue",
            Saturation => "saturation",
            Color => "color",
            Luminosity => "luminosity",
            DestinationIn => return None,
        })
    }
    /// The mode with a CSS name.
    pub fn named(name: &str) -> Option<Self> {
        use Blend::*;
        let all = [
            Normal, Multiply, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight,
            Difference, Exclusion, Hue, Saturation, Color, Luminosity,
        ];
        all.into_iter().find(|mode| mode.css() == Some(name))
    }
}

/// A borrowed display group for one utterance. The original panel,
/// ordinal and physical page identify the placement without storing
/// a second copy of the position on every display command.
#[derive(Clone, Copy, Debug)]
pub struct BalloonInk<'a> {
    board: &'a crate::Comic,
    panel: &'a crate::comics::lettering::panel::Lettered,
    index: usize,
    /// Shaped text on the original sheet, before the group transform.
    pub letters: &'a crate::comics::lettering::LetterPaint,
}
impl<'a> BalloonInk<'a> {
    /// Physical balloon, panel, source text and offsets. The group
    /// transform already includes the translation to the physical leaf.
    pub fn placed(self) -> crate::comics::lettering::sheet::PlacedBalloon<'a> {
        self.board.lettering().place(self.panel, self.index)
    }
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
    /// Drawings that print the text of a box, with those words and their
    /// area in the coordinates of the group.
    Printed(&'a str, Rect),
    /// One shaped pronunciation fragment. The index is in the parent
    /// line's [Line::readings](super::Line::readings). Its glyphs use their own clusters
    /// and never add caret stops to the base text.
    Reading(usize, &'a crate::Reading, &'a crate::ReadingRun),
    /// One inline box with its local origin at the top left. The nested
    /// drawing commands paint its exact appearance.
    Chip(&'a crate::Chip, &'a GlyphRun),
    /// An image owned by a primary cell at zero-based row and column.
    CellImage(usize, usize),
    /// One panel's background, clipped illustration and subsequent border.
    ComicPanel(&'a crate::comics::PanelBox),
    /// A foreground cut-out, drawn after the last panel.
    ComicOverlay(&'a crate::comics::PanelBox),
    /// Dialogue, caption, note or sound effect in uncut board coordinates.
    Balloon(BalloonInk<'a>),
    /// Words set on a picture, on their own axes: the line to their point,
    /// what they stand on, and their lines.
    PictureLabel(&'a crate::PictureLabels, &'a crate::PictureLabel),
    /// An additional clip scoped to this group. Apply the nonzero rule.
    ContourClip(&'a [PathElement]),
    /// Clip, mask and mixing of one element of a design.
    Effect(&'a Effect),
    /// A video poster or fallback, followed by its printable controls.
    Video(&'a Image),
    /// Controls in unmirrored poster-relative coordinates.
    VideoOverlay,
    /// Clip to the box of a design text that is cut at its edge.
    TextCut,
    /// Clip to the visible part of a cropped image.
    ImageCrop,
    /// An editorial element of a standalone section design. The index is
    /// the current decoration in the element's half-open range on this page.
    SectionElement(&'a crate::vdt::RunningElement, usize),
    /// One part of a designed heading, with its index in the enclosing
    /// fragment's heading band. Contains the original line or image commands.
    HeadingElement(&'a crate::vdt::HeadingElement, usize),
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
    /// An optional nonrectangular clip in this group's local coordinates.
    /// Apply it after the transform and intersect with the current clip.
    pub fn contour_clip(&self) -> Option<(&'a [PathElement], Winding)> {
        match self.owner {
            Owner::ContourClip(c) => Some((c, Winding::NonZero)),
            Owner::Effect(e) => e.clip.as_ref().map(|(path, rule)| (&**path, *rule)),
            _ => None,
        }
    }
    /// The alpha of this gradient multiplies the group's, in local coordinates.
    pub fn mask(&self) -> Option<&'a Gradient> {
        match self.owner {
            Owner::Effect(e) => e.mask.as_ref(),
            _ => None,
        }
    }
    /// A group with identity mapping and ordinary source-over painting.
    pub fn new(owner: Owner<'a>) -> Self {
        Self { owner, transform: Transform::IDENTITY, clip: None, opacity: 1.0, blend: Blend::Normal }
    }
}

/// How the shapes of the glyphs are inked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LetterInk {
    /// Filled with the colour of the run.
    #[default]
    Filled,
    /// An outline centred on the edges, over the fill or alone.
    Outline {
        /// Ink of the outline.
        color: crate::Color,
        /// Full width in document pixels.
        width: f64,
        /// Leave the inside unpainted.
        hollow: bool,
    },
    /// Without ink. A drawing stands for them, and an output that keeps
    /// text keeps this one to be searched, copied and read.
    Hidden,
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
    /// Ink of the letters in this output. It is the run's, except in the
    /// links that the document colours there.
    pub color: crate::Color,
    /// Fill, outline or nothing.
    pub ink: LetterInk,
}
impl Letters<'_> {
    /// Map an outline in design units, with y up, to this group's
    /// drawing coordinates. Includes rotation, compression and offsets.
    pub fn placement(&self, glyph: &Glyph) -> Transform {
        self.run.placement(glyph, self.face.metrics().units_per_em).then(Transform::translation(self.origin))
    }

    /// Convert a stroke or halo in document pixels to design units.
    /// Fitting a name to its path shrinks all clusters uniformly. The
    /// surrounding stroke keeps its resolved width, as on a straight line.
    pub fn outline_width(&self, width: f64) -> f64 {
        let units = width * self.face.metrics().units_per_em as f64 / self.run.size;
        if let Some(axes) = self.glyphs.first().and_then(|g| self.run.cluster_transform(g)) {
            units / axes.factor()
        } else {
            units
        }
    }
}

/// A path with a repeating dash pattern, round joins and flat caps.
/// Each value in `pattern` is multiplied by `factor` in the path's
/// coordinate space. An odd-length pattern repeats to give an even
/// sequence of painted and unpainted lengths.
#[derive(Clone, Copy, Debug)]
pub struct Dashed<'a> {
    /// Ordered path segments.
    pub path: &'a [PathElement],
    /// Stroke colour.
    pub color: crate::Color,
    /// Full thickness of the stroke.
    pub width: f64,
    /// Authored alternating lengths.
    pub pattern: &'a [f64],
    /// Physical scaling of the pattern.
    pub factor: f64,
}
impl Dashed<'_> {
    /// Actual lengths, including a second copy for an odd-length pattern.
    pub fn lengths(&self) -> impl Iterator<Item = f64> + '_ {
        let n = self.pattern.len();
        self.pattern.iter().cycle().take(if n.is_multiple_of(2) { n } else { n * 2 }).map(|len| self.factor * len)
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
    /// Decorative glyph fill and centered outline of the specified full
    /// stroke width. The subsequent glyph pass owns the logical text.
    Halo(Letters<'a>, crate::Color, f64),
    /// A repeating dashed path with round joins and flat caps.
    Dashed(Dashed<'a>),
    /// Paint a TeX formula in place of its text marker.
    Equation(EquationInk<'a>),
    /// Draw a vector primitive.
    Path(Path<'a>, Brush),
    /// Fill and then outline one path of a drawing. Its opacity and its
    /// blend mode belong to the group around it.
    Shape(&'a Shape),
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
        let mut shape = scale.then(turn);
        if let Some(Transform([a, b, c, d, ..])) = self.cluster_transform(glyph) {
            // The glyph origin already includes the translation of its cluster.
            shape = shape.then(Transform([a, b, c, d, 0., 0.]));
        }
        shape.then(Transform::translation(glyph.origin))
    }
}
