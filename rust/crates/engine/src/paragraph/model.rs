use crate::{Color, FontId, Point, Rect, WritingMode};
use std::ops::Range;
use std::sync::Arc;

/// One positioned glyph. Origin and advance are measured in document
/// pixels in the line's physical coordinate space. Consecutive glyphs in a
/// cluster share the same source interval, including ligatures and marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// Glyph index in the run's face, or zero for .notdef.
    pub id: u16,
    /// UTF-16 position in the logical displayed line.
    pub cluster: u32,
    /// Exclusive end in the logical displayed line.
    pub cluster_end: u32,
    /// Inclusive UTF-16 origin in the owning source block.
    pub source_start: u32,
    /// Exclusive UTF-16 end in the owning source block.
    pub source_end: u32,
    /// Actual drawing origin, including OpenType placement offsets.
    pub origin: Point,
    /// Pen position immediately before drawing this glyph, along the inline axis.
    pub pen: f64,
    /// Inline advance including applied spacing.
    pub advance: f64,
}

impl Glyph {
    /// UTF-16 source interval relative to the owning block.
    pub fn source(&self) -> Range<usize> {
        self.source_start as usize..self.source_end as usize
    }
}

/// What the composer of ideographs did to the characters of a run, for the
/// document tree. The placed glyphs already have it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Cell {
    /// Room after each character.
    pub tracking: f32,
    /// Where the glyph starts in a box that is not its own.
    pub ink: f32,
    /// Movement across the line.
    pub shift: f32,
    /// The bits below.
    pub marks: u8,
}
impl Cell {
    /// The glyph has a place in its box.
    pub const PLACED: u8 = 1;
    /// The glyph is stretched along the line.
    pub const STRETCHED: u8 = 2;
    pub const SHIFTED: u8 = 4;
    /// A space whose width is set, as between two scripts.
    pub const GAP: u8 = 8;
    /// A stop past the end of the line.
    pub const HANGS: u8 = 16;
    /// Digits or signs combined in one cell.
    pub const COMBINED: u8 = 32;
    /// Explicit directions in design text, whose source spans are local
    /// to measurement and no longer available on the placed page.
    pub const UPRIGHT: u8 = 64;
    pub const SIDEWAYS: u8 = 128;

    pub fn has(self, mark: u8) -> bool {
        self.marks & mark != 0
    }
}

/// Consecutive glyphs with one face, direction, size, color and decoration.
/// The runs in a line are in physical paint order. The text is logical.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    /// An atomic inline box. Its glyph interval carries the replacement
    /// cluster for editing. Render its label and border from this descriptor.
    pub chip: Option<Arc<super::Chip>>,
    /// Native TeX ink in place of the atomic replacement glyph.
    pub equation: Option<Arc<super::Equation>>,
    /// Indices into the line's glyph array.
    pub glyphs: Range<usize>,
    /// UTF-8 bytes within the logical line, including generated hyphens.
    pub text: Range<usize>,
    /// Selected face, including any variation coordinates.
    pub font: FontId,
    /// First face of its list. Another one draws the run when this one lacks
    /// its characters.
    pub asked: FontId,
    /// Authored weight after emphasis. The selected face may be heavier or lighter.
    pub weight: u16,
    /// Requested slant, independent of whether the selected face has an italic design.
    pub italic: bool,
    /// Whether this run uses the reduced size of a subscript or superscript.
    pub script_size: bool,
    /// Lowercase letters drawn using reduced capital glyphs. Code
    /// preserves its logical spelling for copying and source lookup.
    pub small_caps: bool,
    /// The figures asked of the face, as [crate::style::figures::mask] writes them.
    pub(crate) figures: u8,
    /// Em height in document pixels.
    pub size: f64,
    /// Display color.
    pub color: Color,
    /// Unicode bidirectional embedding level.
    pub level: u8,
    /// ISO 15924 tag supplied by the surrounding text for a neutral
    /// run. Ordinary letters carry their own script. The positioned
    /// glyphs already include the effect of this hint.
    pub script_context: Option<[u8; 4]>,
    /// Rotation in clockwise quarter turns about each glyph origin.
    pub rotation: u8,
    /// Local outline scale used for compressed punctuation and upright digits.
    pub scale: Point,
    /// An upright horizontal group in a vertical line (tate-chu-yoko).
    pub combined: bool,
    /// Whether this is a word separator.
    pub space: bool,
    /// Underline the extent of this run.
    pub underline: bool,
    /// Strike through this run.
    pub strike: bool,
    pub(crate) overline: bool,
    /// Bands, lines and dots drawn with this run.
    pub(crate) decor: Option<Arc<super::decor::RunDecor>>,
    /// Span ordinal in the block before shaping, when present.
    pub span: Option<u32>,
    pub(crate) leader: bool,
    /// This face continues the preceding measured word interval.
    pub(crate) continuation: bool,
    pub(crate) link_span: Option<std::num::NonZeroU32>,
    pub(crate) cell: Cell,
    /// The link takes the look that the document gives to its links.
    pub(crate) linked: bool,
    /// Bounds of the visible glyph ink relative to the line's aligned
    /// origin. Whitespace can have advance without ink.
    pub ink: Option<Rect>,
    /// Pen position along the line.
    pub start: f64,
    /// Final inline advance.
    pub advance: f64,
}

impl GlyphRun {
    /// Decorative leader ink. Its visual glyphs occupy an empty range
    /// in the logical string. Omit these glyphs from speech and copy.
    pub fn is_leader(&self) -> bool {
        self.leader
    }
    /// Ordinal of the Markdown link responsible for the clickable area.
    /// This can include punctuation attached to a word. Use [Self::span]
    /// to recover the exact authored formatting independently.
    pub fn hyperlink_span(&self) -> Option<u32> {
        self.link_span.map(|n| n.get() - 1)
    }
    /// Authored destination of this clickable run in the corresponding
    /// text. Look up the text with [crate::Snapshot::line_text] or
    /// [crate::Session::preview_with_text]. The application chooses which
    /// links to activate and how to interpret relative destinations.
    pub fn hyperlink<'a>(&self, text: &'a crate::markup::Text) -> Option<&'a str> {
        text.spans.get(self.hyperlink_span()? as usize)?.hyperlink()
    }
    /// Whether the run advances in reverse logical order.
    pub fn rtl(&self) -> bool {
        self.level & 1 != 0
    }
}

/// Geometry of one row in a source listing. A wrapped row keeps the
/// original row number. Generated labels have no editable source range.
#[derive(Clone, Debug, PartialEq)]
pub struct ListingLine {
    /// Zero-based row within the authored listing.
    pub row: usize,
    /// This visual line follows a soft wrap in the same row.
    pub continued: bool,
    /// More of this row follows on a later visual line.
    pub wrapped: bool,
    /// The author's line number, on the first part of a numbered row.
    pub number: Option<i64>,
    /// Original block-local UTF-16 range intentionally clipped by policy.
    pub clipped: Option<Range<usize>>,
    /// Optional band painted behind this row.
    pub highlight: Option<Color>,
    pub(crate) label: Option<Arc<Line>>,
    /// Numbers of the callouts of this row, after its last part.
    pub(crate) callouts: Arc<[Arc<Line>]>,
    /// For a listing in smaller letters, their part of the size asked for
    /// and how many rows are too long without it.
    pub(crate) shrunk: Option<(f64, usize)>,
}

/// A standard checkbox drawn without asking a font for U+2610 or U+2611.
/// Character-based markers have ordinary glyph runs instead.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskMark {
    /// Whether this task is complete.
    pub checked: bool,
    /// Resolved font weight of the list marker, used for the stroke.
    pub weight: u16,
}

impl TaskMark {
    /// Side of the square in ems of the marker's face.
    pub const SIDE_EM: f64 = 0.6;
    /// Tick vertices in a 100 × 100 square, top left origin, y down.
    pub const TICK: [Point; 3] = [Point::new(22., 52.), Point::new(42., 72.), Point::new(78., 28.)];
    /// Character for copying and assistive technologies.
    pub fn text(self) -> &'static str {
        if self.checked { "☑" } else { "☐" }
    }
    /// Stroke in the same units as the side, centered inside the outline.
    pub fn stroke(self, side: f64) -> f64 {
        side * (f64::from(self.weight) / 7000.).max(0.05)
    }
    pub(crate) fn line(self, style: &crate::ParagraphStyle) -> Arc<Line> {
        let side = style.text.size * Self::SIDE_EM;
        let mut line = Line::spacer(style, side, side, side);
        line.task = Some(self);
        line.text = self.text().into();
        line.plain = 0..1;
        Arc::new(line)
    }
}

impl Line {
    /// Alphabetic baseline measured from the start of the logical line
    /// box in the block direction. In vertical text this includes the
    /// distance from the central axis to the regular family's baseline.
    /// Units are the same as [Self::height].
    pub fn alphabetic_baseline(&self) -> f64 {
        match self.display_equation() {
            Some(_) if self.writing.vertical() => self.height - self.baseline,
            _ => self.baseline + self.alphabetic_offset,
        }
    }

    /// The baseline of the boxes and formulas in the text. On a turned line
    /// it is that of its letters, and not the central axis.
    pub(crate) fn seat(&self, display: bool) -> f64 {
        self.baseline - if self.writing.vertical() && !display { self.alphabetic_offset } else { 0. }
    }

    pub(super) fn loose_ratio(align: crate::Alignment, last: bool, ratio: Option<f64>) -> Option<f64> {
        ratio.filter(|&r| align == crate::Alignment::Justify && !last && r > 3.0)
    }

    /// The ratio considered by the breaker, including a rejected stretch.
    pub fn required_space_ratio(&self) -> Option<f64> {
        self.ragged_space_ratio.or(self.space_ratio)
    }

    pub(crate) fn spacer(style: &crate::ParagraphStyle, width: f64, height: f64, baseline: f64) -> Self {
        Self {
            pen: None,
            fields: None,
            readings: None,
            kunten: None,
            kashida: None,
            code: None,
            cuts: None,
            listing: None,
            task: None,
            base_color: style.text.color,
            overline_color: None,
            drawn: Default::default(),
            text: "".into(),
            source: 0..0,
            plain: 0..0,
            runs: Arc::default(),
            glyphs: Arc::default(),
            letter_edges: Arc::default(),
            invisible: Arc::default(),
            writing: style.writing,
            rtl: style.rtl && !style.writing.vertical(),
            offset: 0.,
            alignment: 0.,
            measure: width,
            hanging_advance: 0.,
            hanging_spaces: None,
            natural: width,
            advance: width,
            height,
            baseline,
            alphabetic_offset: 0.,
            space_ratio: None,
            ragged_space_ratio: None,
            cjk_loose: false,
            letter_spacing: 0.,
            tracking: 0.,
            hyphenated: false,
            hard_hyphen: false,
            inserted_hyphen: false,
            repeated_hyphen: false,
            given_hyphen: false,
            last: true,
            overfull: false,
            number_overflow: false,
            word_overflow: false,
            word_divided: None,
            plain_fallback: false,
            formatted_fallback: false,
            cells: false,
            resumed_wrap: false,
            joined: false,
        }
    }
}

/// How a word too wide for an empty measure was divided. Free
/// joints and normal discretionary breaks have no division kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WordDivision {
    /// A dictionary syllable fit the measure.
    Syllable,
    /// The breaker had to use a grapheme boundary.
    Character,
}

/// Unprinted spaces with individually selectable positions in an editing view.
#[derive(Clone, Debug, PartialEq)]
pub struct HangingSpaces {
    /// UTF-16 offsets relative to the owning block.
    pub source: Range<usize>,
    /// The advance of one space along the writing axis in document pixels.
    pub advance: f64,
}

/// Visible content of a line. Each retained line can be placed again in
/// another frame without reshaping or rewriting its source coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub(super) cuts: Option<Arc<[super::segments::Cut]>>,
    pub(crate) fields: Option<Arc<super::leader::Fields>>,
    pub(crate) readings: Option<Arc<Vec<super::Reading>>>,
    pub(crate) kunten: Option<Arc<Vec<super::Kunten>>>,
    /// Places of the text, in UTF-16 units, before which its letters are
    /// lengthened. One place can be there several times.
    pub(crate) kashida: Option<Arc<[u32]>>,
    pub(crate) code: Option<Arc<Vec<super::CodeBox>>>,
    /// Original row and wrapping information for source listings.
    pub listing: Option<Arc<ListingLine>>,
    /// A task label drawn as geometry. Its text is still available for copying.
    pub task: Option<TaskMark>,
    /// Color of the enclosing paragraph before emphasis paint overrides.
    pub base_color: Color,
    pub(crate) overline_color: Option<Color>,
    pub(super) drawn: super::decor::Drawn,
    /// Letters that are not plain filled shapes.
    pub(crate) pen: Option<Arc<super::pen::LetterPen>>,
    /// Display string in logical order.
    pub text: Arc<str>,
    /// UTF-16 range in the original block, including delimiters at its edges.
    pub source: Range<usize>,
    /// UTF-16 range in the semantic display string before shaping.
    pub plain: Range<usize>,
    /// Physical order, with logical ranges for reading and selection.
    pub runs: Arc<[GlyphRun]>,
    /// All positioned glyphs contiguous in paint order.
    pub glyphs: Arc<[Glyph]>,
    /// Sparse (display UTF-16 boundary, inline distance) entries for
    /// ligatures, tracking and unbroken discretionary segments.
    pub letter_edges: Arc<[(u32, f64)]>,
    /// Original block-local ranges of authored invisible break controls.
    pub invisible: Arc<[Range<usize>]>,
    /// Writing axes.
    pub writing: WritingMode,
    /// Paragraph base direction.
    pub rtl: bool,
    /// Displacement of the line box before applying text alignment.
    pub offset: f64,
    /// Additional physical offset from alignment, applied to all glyphs.
    pub alignment: f64,
    /// Available inline measure after indents, including any hanging space.
    pub measure: f64,
    /// Extra advance allowed past the column for the final ideographic
    /// space. Included in [Self::advance], excluded from [Self::natural].
    pub hanging_advance: f64,
    /// Unprinted editable spaces after the last glyph and their individual
    /// advance. An empty line has a caret stop even when the count is zero.
    pub hanging_spaces: Option<Arc<HangingSpaces>>,
    /// Measured advance before distributing extra word space. A fixed
    /// gap before a proof mark contributes to this measure.
    pub natural: f64,
    /// Final occupied inline extent.
    pub advance: f64,
    /// Physical space occupied in the block direction.
    pub height: f64,
    /// Baseline distance from the top or left edge of the line.
    pub baseline: f64,
    pub(crate) alphabetic_offset: f64,
    /// Effective ratio to the default word space.
    pub space_ratio: Option<f64>,
    /// Ratio that would have been needed to justify this line. When
    /// above three the line retains natural word spaces, with no added
    /// tracking, and `space_ratio` is absent.
    pub ragged_space_ratio: Option<f64>,
    /// A justified line of ideographs that would need more space between its
    /// characters than the settings allow.
    pub cjk_loose: bool,
    /// Set cell by cell, by the composer of ideographic text.
    pub cells: bool,
    /// Tracking in the base text style, before justification.
    pub letter_spacing: f64,
    /// Additional tracking used for justification.
    pub tracking: f64,
    /// An internal word break, including a free joint without an added glyph.
    pub hyphenated: bool,
    /// A break at an existing hard hyphen.
    pub hard_hyphen: bool,
    /// The shaper appended a discretionary '-' to the painted line.
    /// This excludes breaks at authored punctuation, including in URLs.
    pub inserted_hyphen: bool,
    /// Its first hyphen repeats the one that ends the line before, and is
    /// no part of the text.
    pub repeated_hyphen: bool,
    /// Its last hyphen stands where the paragraph says, and is no part of
    /// the text.
    pub(crate) given_hyphen: bool,
    /// This is the end of the paragraph or of a forced line.
    pub last: bool,
    /// The line remains wider than the measure.
    pub overfull: bool,
    /// An emergency cut within an overwide word. A printed hyphen
    /// on its own does not indicate that a word had to be divided.
    pub word_divided: Option<WordDivision>,
    /// An indivisible joining word or number extends past the measure.
    pub word_overflow: bool,
    /// A complete number was kept intact even though it exceeds this measure.
    pub number_overflow: bool,
    /// A plain greedy fallback consumed separators in the exchange text.
    /// Native glyphs and source ranges exclude those separators.
    pub plain_fallback: bool,
    // A formatted overflow (e.g. at a non-breaking space) consumed
    // word boundaries even though plain greedy setting was requested.
    pub(crate) formatted_fallback: bool,
    /// This line belongs to a suffix rebroken from a source cut beside
    /// an exclusion. The exchange text ends at the visible word even if
    /// the paragraph originally used the plain greedy breaker.
    pub resumed_wrap: bool,
    /// No column break falls between this line and the one above. They
    /// share a verse, complete a pair or stand beside the same symbol.
    pub joined: bool,
}
impl Line {
    /// The advance of a stop that hangs past the end of a line of cells. It
    /// is in [Self::advance], and the line is aligned without it.
    pub(crate) fn hung(&self) -> f64 {
        self.runs.iter().filter(|r| r.cell.has(Cell::HANGS)).map(|r| r.advance).sum()
    }
    /// An empty line below this one, on the same grid.
    pub(crate) fn blank(&self) -> Self {
        Self {
            cuts: None,
            fields: None,
            readings: None,
            kashida: None,
            code: None,
            text: "".into(),
            source: self.source.end..self.source.end,
            plain: self.plain.end..self.plain.end,
            runs: Arc::new([]),
            glyphs: Arc::new([]),
            letter_edges: Arc::new([]),
            invisible: Arc::new([]),
            alignment: 0.,
            hanging_advance: 0.,
            hanging_spaces: None,
            natural: 0.,
            advance: 0.,
            space_ratio: None,
            ragged_space_ratio: None,
            cjk_loose: false,
            hyphenated: false,
            hard_hyphen: false,
            inserted_hyphen: false,
            repeated_hyphen: false,
            given_hyphen: false,
            last: true,
            overfull: false,
            ..self.clone()
        }
    }
    /// Advance bounds including final spacing.
    pub fn bounds(&self) -> Rect {
        if self.is_on_path() {
            self.path_bounds()
        } else if self.writing.vertical() {
            Rect::new(0.0, 0.0, self.height, self.advance)
        } else {
            Rect::new(0.0, 0.0, self.advance, self.height)
        }
    }
    /// Run text from the same immutable line.
    pub fn run_text(&self, run: &GlyphRun) -> Option<&str> {
        self.text.get(run.text.clone())
    }
    /// Slice of visual glyphs for this run.
    pub fn run_glyphs(&self, run: &GlyphRun) -> Option<&[Glyph]> {
        self.glyphs.get(run.glyphs.clone())
    }
    /// Display equation carried by this line, excluding inline math.
    pub fn display_equation(&self) -> Option<&super::Equation> {
        let [run] = self.runs.as_ref() else { return None };
        run.equation.as_deref().filter(|e| e.formula.display())
    }
    /// Glyph count requiring a missing-glyph marker.
    pub fn missing_glyphs(&self) -> usize {
        self.runs
            .iter()
            .map(|r| {
                if let Some(eq) = &r.equation {
                    eq.fallback.iter().filter(|g| g.id == 0).count()
                } else if let Some(c) = &r.chip {
                    c.label.as_ref().map_or(0, |l| l.line.missing_glyphs())
                } else {
                    self.glyphs[r.glyphs.clone()].iter().filter(|g| g.id == 0).count()
                }
            })
            .sum::<usize>()
            + self.annotations().flat_map(|r| r.runs.iter()).map(|r| r.line.missing_glyphs()).sum::<usize>()
    }
}

/// What prevented an opening letter from being set at the requested size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InitialNotice {
    /// An ordinary inset has no independent paragraph flow.
    InBox,
    /// The design uses horizontal initials.
    VerticalText,
    /// The first cluster cannot be separated from its neighbour.
    JoiningScript,
    /// No eligible leading letter or number in the text run.
    NoLetter,
    /// A short paragraph reserves the requested depth.
    Reserve,
    /// A short paragraph uses fewer lines.
    Shrink(usize),
    /// A short paragraph keeps the original letter in its body.
    Skip,
    /// The opening fragment has fewer lines than the initial's sink.
    Split,
    /// The initial would leave an empty paragraph.
    EmptyBody,
}
impl InitialNotice {
    /// Reason used by the exchange warning.
    pub fn reason(self) -> &'static str {
        match self {
            Self::InBox => "inBox",
            Self::VerticalText => "verticalText",
            Self::JoiningScript => "joiningScript",
            Self::NoLetter => "noLetter",
            Self::Reserve | Self::Shrink(_) | Self::Skip | Self::EmptyBody => "shortParagraph",
            Self::Split => "split",
        }
    }
    /// Effective policy for a short paragraph, if applicable.
    pub fn handling(self) -> Option<&'static str> {
        match self {
            Self::Reserve => Some("reserve"),
            Self::Shrink(_) => Some("shrink"),
            Self::Skip | Self::EmptyBody => Some("skip"),
            _ => None,
        }
    }
}

/// A shaped opening letter, which may span several graphemes and text lines.
/// The advance and ink are in the same units as the body. Read the placed
/// lines of the first fragment for the final positions and transforms.
#[derive(Clone, Debug, PartialEq)]
pub struct Initial {
    /// Shaped text and its own block-local source address.
    pub letter: Arc<Line>,
    /// A requested family absent from the library, even when a fallback covers the glyph.
    pub unavailable_family: Option<Arc<str>>,
    /// Opening punctuation set outside the column, on the text baseline.
    pub hanging: Option<Arc<Line>>,
    /// Size expressed in body lines before raising the letter.
    pub lines: usize,
    /// One-based body line whose baseline the initial shares.
    pub sink: usize,
    /// Number of body lines whose space must be kept on a short paragraph.
    pub reserve: usize,
    /// Space above the first body line, independent of external margins.
    pub rise: f64,
    /// Inline gap including the letter and designed separation.
    pub room: f64,
    /// Complete original first word for logical reading and export.
    pub word: Arc<str>,
    /// UTF-16 units of that word remaining among the body glyphs.
    pub word_rest: usize,
    /// Range of the letter in the original block, including opening
    /// markup and any hanging punctuation in the exchange format.
    pub exchange_source: Range<usize>,
    /// Original paragraph UTF-16 range in the exchange format.
    pub exchange_plain: Range<usize>,
}

/// An opening decision. A declined initial retains the full body text.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// Visible shaped letter, if the paragraph admits one.
    pub initial: Option<Initial>,
    /// Reason for a fallback, adjustment or split, if any.
    pub notice: Option<InitialNotice>,
}

/// A composed paragraph before page placement.
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    /// A shaped initial or a reason for using regular text instead.
    pub opening: Option<Arc<Opening>>,
    /// Lines in logical order.
    pub lines: Arc<[Arc<Line>]>,
    /// Required block extent without external margins.
    pub depth: f64,
    /// The primary family was unavailable.
    pub substituted: bool,
    /// Emergency wrapping was needed for an overwide or exceptional run.
    pub emergency: bool,
    /// The last line is shorter than the configured threshold.
    pub runt: bool,
    /// Tracking in thousandths of an em used to remove a short final line.
    pub tightened: Option<f64>,
}

impl Paragraph {
    /// Number of missing glyphs across the body and any detached opening text.
    pub fn missing_glyphs(&self) -> usize {
        self.lines
            .iter()
            .chain(self.initial().into_iter().flat_map(|i| i.hanging.iter().chain(std::iter::once(&i.letter))))
            .map(|l| l.missing_glyphs())
            .sum()
    }
    /// Letter beside the first lines, if the setting was admitted.
    pub fn initial(&self) -> Option<&Initial> {
        self.opening.as_deref()?.initial.as_ref()
    }
}

/// Available widths and optional line-specific indents. After the last
/// specified line the final measure repeats. Widths include the indent.
#[derive(Clone, Debug)]
pub struct Measures<'a> {
    /// Available inline extents.
    pub widths: &'a [f64],
    /// Leading displacement, or use paragraph style when empty.
    pub indents: &'a [f64],
    /// Lines, counted from one, that should not end on a divided word.
    pub avoid_hyphens: &'a [u32],
    /// Requested difference from the natural line count.
    pub looseness: i32,
    /// Keep a word whole on a line without any room, as one between two
    /// objects. Otherwise a plain text gives it one letter.
    pub whole_words: bool,
}
impl<'a> Measures<'a> {
    /// A rectangular frame of constant width.
    pub fn uniform(width: &'a f64) -> Self {
        Self { widths: std::slice::from_ref(width), indents: &[], avoid_hyphens: &[], looseness: 0, whole_words: false }
    }
}
