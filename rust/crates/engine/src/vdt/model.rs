use crate::{BlockId, Color, Line, Point, Rect, Transform};
use std::ops::Range;
use std::sync::Arc;

/// A connector end, before the head shortens the line. The native
/// drawing includes its outline. Exchange consumers edit the true tip.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConnectorMark {
    pub kind: &'static str,
    pub point: Point,
    pub angle: f64,
    pub size: f64,
    pub color: Color,
    pub width: Option<f64>,
}

/// Logical role in the publication. Reading order follows the source
/// independently of a page's physical column order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    /// Running text.
    Paragraph,
    /// Heading level, from one to six.
    Heading(u8),
    /// Quotation.
    Quote,
    /// A semantic list item, plus nesting depth.
    ListItem(u8),
    /// Source code.
    Code,
    /// A figure or illustration.
    Figure,
    /// A table including its heading rows.
    Table,
    /// An editorial frame containing source-addressable children.
    Callout,
    /// A note with its original identifier.
    Note(Arc<str>),
    /// A mathematical expression.
    Formula,
    /// A score.
    Score,
    /// A diagram.
    Diagram,
    /// A navigation aid such as a contents list or an index.
    Navigation,
    /// A publication-specific component.
    Other(Arc<str>),
}

/// Source of the text in a placed line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LineRole {
    /// Text from a paragraph.
    Body,
    /// An enlarged letter on the first fragment of a paragraph.
    Initial,
    /// Hanging punctuation immediately before the initial.
    Hanging,
    /// Figure or table caption.
    Caption,
    /// Closing note of a figure or table, separate from a chapter footnote.
    ResourceNote,
    /// List or note marker.
    Marker,
    /// A row and column in a table, both zero-based.
    Cell(usize, usize),
    /// A possibly numbered or repeated title on a boxed passage.
    CalloutTitle,
    /// The text printed on the label tab of a boxed passage.
    CalloutLabel,
    /// An automatically generated label or index entry.
    Generated,
    /// An annotation displayed above or beside base text.
    Annotation,
}

impl LineRole {
    /// Whether this line carries text in the source paragraph.
    pub fn is_text(self) -> bool {
        matches!(self, Self::Body | Self::Initial | Self::Hanging)
    }
}

/// Physical geometry of a drawn task label before the fragment transform.
/// Apply the same transform as for adjacent text. The tick remains upright
/// in physical axes in both vertical and right-to-left writing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskBox {
    /// Full square, including the outline.
    pub bounds: Rect,
    /// Width of both the outline and the tick, in layout pixels.
    pub stroke: f64,
    /// Ink of the marker.
    pub color: Color,
    /// Whether to paint the tick.
    pub checked: bool,
}

impl TaskBox {
    /// Centerline of the outline. Its outside edge coincides with the square.
    pub fn outline(self) -> Rect {
        self.bounds.expand(-self.stroke / 2.)
    }
    /// The two straight segments of a check, with a round join and round caps.
    pub fn tick(self) -> Option<[Point; 3]> {
        self.checked.then(|| {
            crate::TaskMark::TICK.map(|p| {
                Point::new(
                    self.bounds.x + p.x * self.bounds.width / 100.,
                    self.bounds.y + p.y * self.bounds.height / 100.,
                )
            })
        })
    }
}

/// A reusable composed line at one particular physical page location.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLine {
    /// Location and natural advance before text alignment, in the existing
    /// Postext box convention.
    pub bounds: Rect,
    /// Shaped line with positions relative to its aligned top-left.
    pub line: Arc<Line>,
    /// Source and purpose.
    pub role: LineRole,
    // Difference between translating a paragraph-local baseline and
    // adding the same offset to the already translated line box.
    baseline_shift: f64,
}

impl PlacedLine {
    pub(crate) fn title_separator(&self, next: &Self) -> bool {
        let line = &self.line;
        self.role == LineRole::CalloutTitle
            && next.role == self.role
            && !line.last
            && !line.hyphenated
            && !line.text.ends_with(' ')
            && next.line.plain.start > line.plain.end
    }

    /// Place an independently positioned line in a sheet or frame.
    pub fn new(bounds: Rect, line: Arc<Line>, role: LineRole) -> Self {
        Self { bounds, line, role, baseline_shift: 0. }
    }

    /// Keep shaping shareable when the same local row is placed at
    /// different origins. An absolute baseline is formed by translating
    /// the paragraph's local baseline once, just as its line box is.
    pub(crate) fn at_row(mut self, top: f64, depth: f64) -> Self {
        if depth != 0. && !self.line.writing.vertical() {
            let baseline = self.line.baseline;
            let at = top + (depth + baseline);
            self.baseline_shift = at - (self.bounds.y + baseline);
        }
        self
    }

    // A split in vertical flow resets a measured line to the head
    // of its new column. Preserve the subtraction performed on the
    // original row by the exchange format. This offset is independent
    // of the vertical glyphs' central axis.
    pub(crate) fn reset_vertical_row(&mut self, measured: usize) {
        let y = measured as f64 * self.line.height;
        let base = self.line.alphabetic_baseline();
        self.baseline_shift = ((y + base) - y) - base;
    }

    // A column group first places an entire stack at a narrow
    // measure. Each column translates that stack to the group's top
    // before the surrounding frame moves onto the sheet. Preserve
    // this addition order without copying the shared shaped lines.
    pub(crate) fn in_column(
        &mut self,
        axes: crate::Transform,
        child: f64,
        shift: f64,
        sheet: f64,
        nested: f64,
        depth: f64,
    ) {
        let vertical = self.line.writing.vertical();
        let base = if vertical { self.line.alphabetic_baseline() } else { self.line.baseline };
        let at = (depth + base + nested) + child;
        let y = (at + shift) + sheet;
        if vertical {
            // Only the exchange offset uses the alphabetic baseline.
            // Upright glyphs remain on the physical central axis.
            self.baseline_shift = (y - axes.bounds(self.bounds).y) - base;
        } else {
            self.baseline_shift = y - (self.bounds.y + base);
        }
    }

    // A caption's local origin and baseline each move once onto the
    // sheet, then once with a closing stack. Preserve the two additions
    // even when regrouping would change only the last bit.
    pub(crate) fn on_resource(&self, delta: Point, foot: Option<f64>) -> Self {
        let mut placed = self.relocated(self.bounds.translate(delta));
        if matches!(self.role, LineRole::Caption | LineRole::ResourceNote) && !self.line.writing.vertical() {
            let at = foot.unwrap_or(delta.y);
            let shift = delta.y - at;
            placed.bounds.y = at + self.bounds.y + shift;
            placed.baseline_shift = (at + self.baseline() + shift) - (placed.bounds.y + self.line.baseline);
        }
        placed
    }

    /// Stand on the row of a line that this one replaces. A box adds the
    /// same distances in another order, which can change their last bit.
    pub(crate) fn take_row(&mut self, old: &Self) {
        if self.line.writing.vertical() {
            self.bounds.x = old.bounds.x;
        } else {
            self.bounds.y = old.bounds.y;
        }
        self.baseline_shift = old.baseline_shift;
    }

    pub(crate) fn relocated(&self, bounds: Rect) -> Self {
        Self { bounds, ..self.clone() }
    }

    /// Query the checkbox without inspecting any drawing commands.
    pub fn task_box(&self) -> Option<TaskBox> {
        let task = self.line.task?;
        let bounds = self.advance_bounds();
        Some(TaskBox { bounds, stroke: task.stroke(bounds.width), color: self.line.base_color, checked: task.checked })
    }

    /// Alphabetic baseline offset in the logical 1.x exchange VDT.
    /// Vertical native glyph positions already refer to the central axis.
    /// This includes the placement adjustment for the current row.
    /// [Line::alphabetic_baseline] returns the paragraph-local value.
    /// The font argument remains for compatibility.
    pub fn exchange_baseline(&self, _fonts: &crate::FontLibrary) -> f64 {
        if self.baseline_shift == 0. || self.line.writing.vertical() {
            self.line.alphabetic_baseline() + self.baseline_shift
        } else {
            self.baseline() - self.bounds.y + self.line.alphabetic_offset
        }
    }
    /// Unjustified logical box of a line in a 1.x exchange frame.
    /// On a mirrored page the advance starts at the right edge.
    pub fn exchange_bounds(&self, axes: crate::Transform) -> Rect {
        let mut b = self.bounds;
        if axes.0[0] < 0. && (self.line.rtl || self.role == LineRole::Body) && !self.line.is_on_path() {
            // The 1.x box begins at the logical leading edge regardless
            // of how the glyphs are aligned within the available measure.
            b.x += self.line.measure - self.line.natural;
        }
        axes.bounds(b)
    }
    /// Physical origin for positioned glyphs, including text alignment.
    pub fn origin(&self) -> Point {
        let p = self.bounds.origin();
        if self.line.writing.vertical() {
            Point::new(p.x, p.y + self.line.alignment)
        } else {
            Point::new(p.x + self.line.alignment, p.y + self.baseline_shift)
        }
    }
    /// Advance box for one aligned field gap in the upright fragment.
    /// Apply [Fragment::transform] to obtain a rectangle on the page.
    /// The index refers to [Line::tabs], including repeated literal stops.
    pub fn tab_bounds(&self, index: usize) -> Option<Rect> {
        let tab = self.line.tabs().get(index)?;
        let origin = self.origin();
        Some(Rect::new(origin.x + tab.x, origin.y, tab.end - tab.start, self.line.height))
    }
    /// Actual ink of a solid tab rule in upright fragment coordinates.
    /// Text leaders are regular positioned runs. Apply [Fragment::transform]
    /// to place the result on the page, as for [Self::tab_bounds].
    pub fn tab_rule_bounds(&self, index: usize) -> Option<Rect> {
        let leader = self.line.tabs().get(index)?.leader.as_ref()?;
        if leader.kind != crate::TabLeaderKind::Rule {
            return None;
        }
        let em = self.line.tab_em()?;
        let thickness = (0.05 * em).max(0.5);
        let y = self.baseline() + 0.1 * em - thickness / 2.;
        Some(Rect::new(self.origin().x + leader.x, y, leader.width, thickness))
    }
    /// Bounds of the inline advance after alignment and justification.
    pub fn advance_bounds(&self) -> Rect {
        self.line.bounds().translate(self.origin())
    }
    /// Bounds of one pronunciation in upright fragment coordinates.
    /// Apply [Fragment::transform] to obtain a rectangle on the page.
    pub fn reading_bounds(&self, index: usize) -> Option<Rect> {
        self.line.readings().get(index)?.ink_bounds().map(|b| b.translate(self.origin()))
    }
    /// Bounds of one code box including its border, in the same space
    /// as [Self::reading_bounds]. Index from [Line::code_boxes].
    pub fn code_bounds(&self, index: usize) -> Option<Rect> {
        self.line.code_boxes().get(index).map(|c| c.bounds().translate(self.origin()))
    }
    /// Union of visible glyphs, inline decoration, pronunciation ink and tab rules.
    pub fn ink_bounds(&self) -> Option<Rect> {
        if self.line.task.is_some() {
            return Some(self.advance_bounds());
        }
        let glyphs = self
            .line
            .runs
            .iter()
            .filter_map(|run| run.ink)
            .chain(
                self.line
                    .code_boxes()
                    .iter()
                    .filter(|c| c.frame.background.a != 0 || c.frame.stroke.a != 0)
                    .map(crate::CodeBox::bounds),
            )
            .chain(self.line.annotations().filter_map(crate::Reading::ink_bounds))
            .chain(self.line.overlines().map(|r| r.bounds(&self.line)))
            .chain(self.line.highlights().iter().chain(self.line.marks()).map(|m| m.bounds))
            .reduce(Rect::union)
            .map(|r| r.translate(self.origin()));
        if self.line.tabs().is_empty() {
            return glyphs;
        }
        let rules = (0..self.line.tabs().len()).filter_map(|i| self.tab_rule_bounds(i));
        glyphs.into_iter().chain(rules).reduce(Rect::union)
    }
    /// Advance and ink together, including overhanging glyphs.
    pub fn paint_bounds(&self) -> Rect {
        let bounds = self.advance_bounds();
        self.ink_bounds().map_or(bounds, |r| r.union(bounds))
    }
    /// Baseline y for horizontal lines or x for vertical lines.
    pub fn baseline(&self) -> f64 {
        if self.line.writing.vertical() {
            self.bounds.x + self.line.baseline
        } else {
            self.bounds.y + self.line.baseline + self.baseline_shift
        }
    }
    /// Locate the origin of a shaped glyph in page coordinates.
    pub fn glyph_origin(&self, index: usize) -> Option<Point> {
        Some(self.origin() + self.line.glyphs.get(index)?.origin)
    }
    /// Logical text of this line. Display equations have no running text.
    /// Their replacement character remains accessible on the underlying line.
    pub fn text(&self) -> &str {
        if self.line.display_equation().is_some() { "" } else { &self.line.text }
    }
}

/// An image placed on a physical page. Encoded bytes remain with the
/// document's resource provider. Decoding can be deferred until drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Stable identifier in the publication.
    pub id: Arc<str>,
    /// File key supplied to the resource resolver, if present.
    pub file: Option<Arc<str>>,
    /// Static video artwork and playback data. The file above is always a poster for this variant.
    pub video: Option<Arc<super::Video>>,
    /// Nodes, steps and description of a picture drawn from a source.
    pub diagram: Option<Arc<super::Diagram>>,
    /// Optional embedded vector source.
    pub svg: Option<Arc<str>>,
    /// Physical destination.
    pub bounds: Rect,
    /// Accessible description distinct from the caption.
    pub alt: Arc<str>,
    /// Whether a screen reader should skip this image.
    pub decorative: bool,
    /// Visible fractional source after cropping, including any plate enlargement.
    pub crop: Option<Rect>,
    /// Intrinsic pixel dimensions when supplied.
    pub intrinsic: Option<(u32, u32)>,
    /// Its pieces, when it frames a box of other proportions.
    pub slices: Option<Arc<super::ImageSlices>>,
    /// The picture is painted in this color alone. Its own colors are not used.
    pub tint: Option<Color>,
    /// Words that its figure sets on it.
    pub labels: Option<Arc<super::PictureLabels>>,
}

impl Image {
    /// A decorative picture that a writer has drawn itself.
    #[cfg(feature = "publication")]
    pub(crate) fn drawing(svg: Arc<str>, bounds: Rect) -> Self {
        Self {
            id: "illustration".into(),
            file: None,
            svg: Some(svg),
            bounds,
            alt: "".into(),
            decorative: true,
            crop: None,
            video: None,
            diagram: None,
            intrinsic: None,
            slices: None,
            tint: None,
            labels: None,
        }
    }
    /// Accessible description, with an authored resource caption as a
    /// fallback. A decorative picture and an unlabelled picture both
    /// return an empty string. Check [Image::decorative] to distinguish them.
    pub fn alternative<'a>(&'a self, document: &'a crate::Document) -> &'a str {
        if self.decorative {
            return "";
        }
        if let Some(alt) = self.labels.as_ref().and_then(|l| l.alternative.as_deref()) {
            return alt;
        }
        if !self.alt.trim().is_empty() {
            return &self.alt;
        }
        let Some(resource) = document.resource(&self.id) else {
            return "";
        };
        let c = &resource.metadata()["caption"];
        c.as_str().or_else(|| c["text"].as_str()).unwrap_or_default().trim()
    }
    /// Destination of the full uncropped image. A display-list clip limits
    /// painting to the visible bounds when a crop is present.
    pub fn destination(&self) -> Rect {
        let Some(c) = self.crop else { return self.bounds };
        let w = self.bounds.width / c.width;
        let h = self.bounds.height / c.height;
        Rect::new(self.bounds.x - c.x * w, self.bounds.y - c.y * h, w, h)
    }
}

/// One logical cell of a placed table.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// Logical text before line breaking and discretionary hyphens.
    pub content: Arc<str>,
    /// Attributed value and source mapping when a cell contains markup.
    /// Plain cells have an identity mapping and use [Self::content] directly.
    pub rich_text: Option<Arc<crate::markup::Text>>,
    /// Picture above the text, already aligned and positioned in page coordinates.
    pub image: Option<Arc<Image>>,
    /// Resolved text alignment in this cell.
    pub alignment: crate::Alignment,
    /// Top row.
    pub row: usize,
    /// Leftmost column.
    pub column: usize,
    /// Index in the original row array, even if a previous cell spanned
    /// several columns. Generated cells have no source index.
    pub source_column: Option<usize>,
    /// Rows occupied, including the first.
    pub row_span: usize,
    /// Columns occupied, including the first.
    pub column_span: usize,
    /// Row or column header.
    pub header: bool,
    /// Cell border box in page coordinates.
    pub bounds: Rect,
    /// Background fill.
    pub fill: Color,
    /// Placed lines in the parent fragment belonging to this cell.
    pub lines: Range<usize>,
}

/// Which edges to paint. Booktabs strokes can have different widths.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TableRules {
    /// No painted borders.
    None,
    /// Stroke the outline of each primary cell.
    Grid,
    /// Top and bottom edges of each primary cell.
    Horizontal,
    /// Stroke only the table's outer frame.
    Outer,
    /// Ink rectangles for the top, span, header, group and bottom rules.
    /// These are in page coordinates, in paint order.
    Booktabs(Arc<[Rect]>),
}

impl TableRules {
    pub(crate) fn translated(&self, delta: crate::Point) -> Self {
        match self {
            Self::Booktabs(rules) => Self::Booktabs(rules.iter().map(|r| r.translate(delta)).collect()),
            _ => self.clone(),
        }
    }
}

/// A run of rows of a table that was cut to fit its places.
#[derive(Clone, Debug, PartialEq)]
pub struct TablePart {
    /// First row of the part. The header stands over it again when it is
    /// not the first of the table.
    pub start: usize,
    /// The row after the last one.
    pub end: usize,
    /// The table goes on in another column or on another page.
    pub continues: bool,
    /// The table with all its rows, for output without pages. The lines of
    /// its cells do not belong to this fragment.
    pub whole: Arc<Table>,
}

/// Geometry of a table, including grid and header associations.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Assessment area bound to this table, if it is an exercise sheet.
    pub answer: Option<Arc<crate::exercises::AnswerBox>>,
    /// The rows that stand here, when the table was cut. Its cells keep the
    /// row numbers of the whole table.
    pub part: Option<Arc<TablePart>>,
    /// Physical border box.
    pub bounds: Rect,
    /// Number of logical rows.
    pub rows: usize,
    /// Number of columns.
    pub columns: usize,
    /// Number of initial header rows.
    pub header_rows: usize,
    /// Row-major cell order, with merged cells appearing once.
    pub cells: Arc<[Cell]>,
    /// Pattern of visible rules, independent of the cell fills.
    pub rules: TableRules,
    /// Grid stroke color.
    pub stroke: Color,
    /// Grid stroke width, or the largest configured booktabs stroke.
    pub stroke_width: f64,
    /// Its round corners, when it has them.
    pub frame: Option<Arc<super::TableFrame>>,
}

impl Table {
    /// The table with all its rows.
    pub fn entire(&self) -> &Table {
        self.part.as_ref().map_or(self, |p| &p.whole)
    }

    /// Whether these rows follow others set before.
    pub fn is_continuation(&self) -> bool {
        self.part.as_ref().is_some_and(|p| p.start > 0)
    }

    /// The row after the last one that stands here.
    pub fn end_row(&self) -> usize {
        self.part.as_ref().map_or(self.rows, |p| p.end)
    }

    /// The rows that stand here, numbered from zero without gaps, for a
    /// format that writes each part as a table of its own.
    pub(crate) fn compact(&self) -> std::borrow::Cow<'_, Table> {
        let Some(part) = &self.part else { return std::borrow::Cow::Borrowed(self) };
        let rest = part.start.max(self.header_rows);
        let skipped = if part.start > 0 { rest - self.header_rows } else { 0 };
        let at = |row: usize| if row < rest { row } else { row - skipped };
        let cells = self.cells.iter().map(|c| Cell { row: at(c.row), ..c.clone() }).collect();
        std::borrow::Cow::Owned(Table { rows: part.end - skipped, cells, part: None, ..self.clone() })
    }

    /// The row of the whole table that is row `row` of [Table::compact].
    pub(crate) fn whole_row(&self, row: usize) -> usize {
        match &self.part {
            Some(p) if p.start > 0 && row >= self.header_rows => row - self.header_rows + p.start.max(self.header_rows),
            _ => row,
        }
    }

    /// Whether row `row` is here as a repeated header, which the first part
    /// already gave.
    pub fn is_repeated(&self, row: usize) -> bool {
        self.is_continuation() && row < self.header_rows
    }

    /// Cell whose top left corner occupies this logical grid position.
    /// Slots hidden under a span do not introduce a second cell.
    pub fn grid_cell(&self, row: usize, column: usize) -> Option<&Cell> {
        let i = self.cells.binary_search_by_key(&(row, column), |c| (c.row, c.column)).ok()?;
        self.cells.get(i)
    }
    /// Visible cell from its original row and array index. Dense rows
    /// can include hidden slots. Compact rows can omit those slots.
    pub fn source_cell(&self, row: usize, column: usize) -> Option<&Cell> {
        // Within each row preparation consumes entries in source order
        // and only then synthesizes padding cells.
        let i =
            self.cells.binary_search_by_key(&(row, column), |c| (c.row, c.source_column.unwrap_or(usize::MAX))).ok()?;
        self.cells.get(i).filter(|c| c.source_column.is_some())
    }
}

/// Specialized content placed alongside text.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Object {
    /// A physical view of an illustrated page or spread.
    Comic(super::Comic),
    /// Deferred image.
    Image(Image),
    /// Native table.
    Table(Table),
    /// An embedded vector or diagram with an accessible text alternative.
    Vector {
        /// Physical border box.
        bounds: Rect,
        /// Preserved self-contained SVG.
        svg: Arc<str>,
        /// Equivalent verbal description.
        alt: Arc<str>,
    },
}

/// Source of a field printed on a callout, relative to its opening block.
/// The absolute coordinates can change while a page remains shared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalloutOrigin {
    /// UTF-16 interval of the original attribute, excluding its quotes.
    pub source: Range<usize>,
    /// Each UTF-16 boundary in the line directly addresses the field.
    /// A composite numbered title can identify a note without mapping its
    /// generated label to that note.
    pub direct: bool,
}

/// A label tab attached to the first piece of a callout. Coordinates use
/// the same pre-transform page space as [Fragment::bounds].
#[derive(Clone, Debug, PartialEq)]
pub struct CalloutTab {
    /// Actual background rectangle, including horizontal padding.
    pub bounds: Rect,
    /// What the words stand on.
    pub background: Color,
    /// Its own surface. A tab joined to the box is part of the outline of
    /// the box and has none.
    pub paint: Option<super::BoxPaint>,
    /// Rule extending from the tab to the other edge of the frame.
    pub rule: Option<(Rect, Color)>,
    /// Unbroken label and its positioned glyphs.
    pub line: PlacedLine,
    /// Label before shaping.
    pub text: Arc<crate::markup::Text>,
    /// Address of the label in the opening fence, when available.
    pub origin: Option<CalloutOrigin>,
}

/// One physical portion of a boxed passage. Child indexes are local to
/// the page containing this frame. A continuation has its own bounds
/// and title lines, while all parts share the opener's source block.
#[derive(Clone, Debug, PartialEq)]
pub struct Callout {
    /// Box fill and border, excluding the label's external rise.
    pub backing: Rect,
    /// Original title on the first piece. Repeated headings are generated.
    pub title_origin: Option<CalloutOrigin>,
    /// Label painted only on the first piece.
    pub label: Option<CalloutTab>,
    /// Highlight bands extending through the frame's padding.
    pub highlights: Arc<[(Rect, Color)]>,
    /// Column groups directly owned by this portion of the frame.
    pub groups: Arc<[super::ColumnGroup]>,
    /// Resolved style identifier.
    pub style: Arc<str>,
    /// Span requested by the fence or its style, before fitting on this sheet.
    pub span: &'static str,
    /// Placement requested by the fence or its style, including automatic placement.
    pub placement: &'static str,
    /// Inner body rectangle after padding and title furniture.
    pub body: Rect,
    /// All descendant fragments in paint order, excluding the frame itself.
    pub children: Range<usize>,
    /// Effective title before line breaking and continuation labels.
    pub title: Arc<crate::markup::Text>,
    /// Physical title lines on this particular portion.
    pub header: Arc<[PlacedLine]>,
    /// "Continued" under the last line of a portion that goes on. The page
    /// prints it among its decorations, as it is no part of the text.
    pub onward: Arc<[PlacedLine]>,
    /// Background and border, with the outline of a joined tab.
    pub paint: super::BoxPaint,
    /// Accent strip in physical coordinates and its paint.
    pub stripe: Option<(Rect, super::BoxPaint)>,
    /// Icon, marker and design of the box, if it has any.
    pub art: Option<Arc<super::CalloutArt>>,
}

impl Callout {
    /// A separator consumed by a title wrap belongs to the 1.x
    /// text stream. A forced break inside a token has no separator.
    pub(crate) fn wrapped_space(&self, placed: &PlacedLine) -> bool {
        let next = self.header.partition_point(|p| p.line.plain.start <= placed.line.plain.start);
        self.header.get(next).is_some_and(|p| placed.title_separator(p))
    }

    /// Origin of the requested display field. Other line roles have no
    /// field on this frame. See [crate::Snapshot::callout_source].
    pub fn origin(&self, role: LineRole) -> Option<&CalloutOrigin> {
        match role {
            LineRole::CalloutTitle => self.title_origin.as_ref(),
            LineRole::CalloutLabel => self.label.as_ref()?.origin.as_ref(),
            _ => None,
        }
    }
}

/// One entry of a generated table of contents. Source ownership stays
/// with the directive. Use [crate::Snapshot::contents_destination] to
/// follow the entry and [crate::Snapshot::source] on `target` to edit it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContentsEntry {
    /// Heading, part fence or first citation of a resource that supplied
    /// the entry, even without ink.
    pub target: BlockId,
    /// Heading level in 1 through 6. A part divider has level zero.
    pub level: u8,
    /// Title without a counter, leader, folio or subtitle.
    pub title: Arc<str>,
    /// Counter or part mark, possibly empty for a counted heading.
    pub number: Arc<str>,
    /// Whether this entry advances a counter.
    pub numbered: bool,
    /// Author or other secondary line from the heading attributes.
    pub subtitle: Option<Arc<str>>,
    /// Printed folio from the layout pass used to measure this entry.
    pub label: Option<Arc<str>>,
    /// Decorative text shaped on the last title line. Its glyph runs
    /// satisfy [GlyphRun::is_leader](super::super::GlyphRun::is_leader)
    /// and have empty logical ranges.
    pub leader: Option<Arc<str>>,
    /// First painted block associated with the structural target.
    pub destination: Option<BlockId>,
    /// The head of a kept block, set again above the entries that go on in
    /// another column. It is not one more entry.
    pub continued: bool,
    /// Figure or table a row of a list of resources names.
    pub resource: Option<Arc<str>>,
    /// Its place in a longer book that gives the rows of the list. The
    /// target is then no block of this document.
    pub book: Option<Arc<BookRow>>,
}

/// A row that a [BookContext](crate::BookContext) gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BookRow {
    /// Page of the longer book, counted from zero.
    pub page: Option<usize>,
    /// Colours of a part, by their name in the palette.
    pub palette: std::collections::BTreeMap<Arc<str>, Arc<str>>,
    /// Resource type of the list. Only a list of resources has one.
    pub list: Option<Arc<str>>,
    /// Place of a title or a part among those of the longer book.
    pub(crate) head: Option<usize>,
}

/// Purpose of one paragraph synthesized from authored content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeneratedKind {
    /// A contents row, including its independent navigation target.
    Contents(Arc<ContentsEntry>),
    /// An entry of an index with its pages, or several that stand together.
    Index(Arc<IndexEntry>),
    /// An entry of a glossary with its pages. It names the term.
    Glossary(Arc<str>),
    /// The definition of a term, set beside the line that uses it.
    Definition(Arc<str>),
    /// A standalone run-in label, closing mark, or both in an empty statement.
    Statement,
    /// A paragraph of a printed exercise that joins several blocks or none,
    /// such as a word bank, a row of options or a key. It names the opening
    /// block of the exercise. A list of solutions stands elsewhere.
    Exercise(BlockId),
    /// Title of a bibliography.
    BibliographyHeading,
    /// Formatted entry with the original work identifier.
    BibliographyEntry(Arc<str>),
    /// A note created by the document's citation style, or for the printed
    /// address of a link.
    CitationNote(Arc<str>),
}

/// One row of an index. A term without pages of its own is set together
/// with the first of its subentries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    /// Letter or word above it when it opens a group of the index.
    pub head: Option<Arc<str>>,
    /// Its terms, from the main one down.
    pub terms: Arc<[IndexTerm]>,
}

/// A term of an index with its pages and cross-references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexTerm {
    /// Zero for a main entry.
    pub level: usize,
    /// UTF-16 interval in the text of its row.
    pub range: std::ops::Range<usize>,
}

/// Placed artwork for a single part row in a generated contents list.
/// All elements share the row's single destination and transform.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentsDesign {
    /// Elements in drawing order, in the untransformed fragment.
    pub elements: Arc<[PartElement]>,
    /// Text in element order. These are synthetic and noneditable.
    pub lines: Arc<[PlacedLine]>,
}

/// A code printed beside a note. Its top is level with the first line.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteCode {
    /// Bit-packed modules before scaling.
    pub symbol: Arc<crate::media::qr::Symbol>,
    /// Encoded address.
    pub text: Arc<str>,
    /// Distance from the left edge of the note.
    pub offset: f64,
    /// Side of the plate, including the quiet zone.
    pub side: f64,
    /// Light modules on each side.
    pub quiet_zone: u8,
    /// Module side in layout pixels.
    pub module_size: f64,
    /// Dark ink.
    pub color: crate::Color,
}

/// Source-independent text attached to an existing block address. Several
/// such paragraphs can belong to a directive or one citation-bearing block.
#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    /// Stable within the composed revision, including across page breaks.
    pub ordinal: usize,
    /// Semantic role and work or note identity.
    pub kind: GeneratedKind,
    /// Visible overlay of a reserved division row, when present.
    pub design: Option<Arc<ContentsDesign>>,
    /// Text addressed by the placed runs. A placed citation note includes
    /// its number and gap. The citation edition retains its unnumbered body.
    pub text: crate::markup::Text,
    /// Code beside the first line, which opens the address of a link note.
    pub code: Option<Arc<NoteCode>>,
    /// This paragraph logically precedes the source block.
    pub before: bool,
    /// UTF-16 interval relative to the owning block. A list has an insertion point.
    pub source: std::ops::Range<usize>,
}
/// A contiguous part of a logical block placed in a single frame.
/// Blocks can have multiple fragments, including on different pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    /// Structural heading retained as a zero-depth destination. It has
    /// no drawn lines. Resolve its logical title with [crate::Snapshot::block].
    pub hidden: bool,
    /// Initial setting or fallback on the opening fragment only.
    pub opening: Option<Arc<crate::Opening>>,
    /// Index of the enclosing frame within this page, if any.
    pub parent: Option<usize>,
    /// Frame geometry and furniture for an inset passage.
    pub callout: Option<Arc<Callout>>,
    /// Resolved caption with its semantic label and description.
    pub caption: Option<Arc<crate::markup::Text>>,
    /// Padded fill behind the caption in local fragment coordinates, before the transform.
    pub caption_background: Option<Arc<(Rect, Color)>>,
    /// Text below a resource, with offsets relative to the authored note.
    pub resource_note: Option<Arc<crate::markup::Text>>,
    /// Text of a generated paragraph sharing the source block's address.
    pub generated: Option<Arc<Generated>>,
    /// The words of a hidden heading, with its number.
    pub(crate) title: Option<Arc<crate::markup::Text>>,
    /// Its lines, which have no height. Nothing paints or reads them.
    pub title_lines: Arc<[PlacedLine]>,
    /// The type of a hidden heading or of a generated paragraph, which has no
    /// block of its own.
    pub(crate) written: Option<Arc<crate::ParagraphStyle>>,
    /// Logical owner. Use the snapshot to resolve the current source extent.
    pub block: BlockId,
    /// Semantic role for reading order and accessible output.
    pub role: Role,
    /// Text frame index in reading order.
    pub column: usize,
    /// True for an out-of-flow object reserved above or below the text.
    pub floating: bool,
    /// Occupied rectangle in the fragment's coordinate frame, including
    /// trailing spacing. Use [Fragment::page_bounds] on a turned object.
    pub bounds: Rect,
    /// Lines in logical order.
    pub lines: Arc<[PlacedLine]>,
    /// An optional nontext object.
    pub object: Option<Arc<Object>>,
    /// First source line within the original shaped block. On a callout
    /// this counts layout rows, including rows inside nested frames.
    /// Use a child's own source range to address editable text.
    pub first_line: usize,
    /// True if this includes the last line of the logical block.
    pub last: bool,
    /// Additional mapping of physical coordinates for this fragment.
    pub transform: Transform,
    /// ISO language tag for the content.
    pub language: Arc<str>,
    /// Resource or explicit anchor name if present.
    pub anchor: Option<Arc<str>>,
}

impl Fragment {
    /// The depth of an upright figure or table with its caption and its note,
    /// without the room that the flow leaves after it.
    pub(crate) fn drawn_depth(&self) -> f64 {
        let body = match self.object.as_deref() {
            Some(Object::Image(i)) => Some(i.bounds),
            Some(Object::Table(t)) => Some(t.bounds),
            Some(Object::Vector { bounds, .. }) => Some(*bounds),
            _ => None,
        };
        let bar = self.caption_background.as_deref().map(|c| c.0);
        let ends = body.into_iter().chain(bar).chain(self.lines.iter().map(|l| l.bounds)).map(|r| r.bottom());
        ends.reduce(f64::max).map_or(self.bounds.height, |end| end - self.bounds.y)
    }

    /// Inline source of a caption, note or rich table cell. The first
    /// code unit is local to that resource field, never to the paragraph
    /// that introduced the object. Plain cells use [Cell::content].
    pub fn resource_text(&self, role: LineRole) -> Option<&crate::markup::Text> {
        match role {
            LineRole::Caption => self.caption.as_deref(),
            LineRole::ResourceNote => self.resource_note.as_deref(),
            LineRole::Cell(row, column) => {
                let Object::Table(table) = self.object.as_deref()? else { return None };
                // The row can stand in another part of a table that was cut.
                let whole = || table.part.as_ref()?.whole.grid_cell(row, column);
                table.grid_cell(row, column).or_else(whole)?.rich_text.as_deref()
            }
            _ => None,
        }
    }

    /// Number of addressable lines, including a frame's title and label.
    pub fn line_count(&self) -> usize {
        self.lines.len() + self.callout.as_ref().map_or(0, |c| c.header.len() + usize::from(c.label.is_some()))
    }

    /// Borrow a line by its local [crate::LineId] index.
    /// Body indices are unchanged. Frame titles precede their label.
    pub fn positioned_line(&self, index: usize) -> Option<&PlacedLine> {
        if let Some(line) = self.lines.get(index) {
            return Some(line);
        }
        let callout = self.callout.as_ref()?;
        let i = index - self.lines.len();
        if i == callout.header.len() {
            return Some(&callout.label.as_ref()?.line);
        }
        callout.header.get(i)
    }

    /// Borrow all positioned lines in the order used for editing. Child
    /// paragraphs have their own fragments and never appear twice.
    pub fn positioned_lines(&self) -> impl DoubleEndedIterator<Item = &PlacedLine> {
        self.lines.iter().chain(
            self.callout.iter().flat_map(|frame| frame.header.iter().chain(frame.label.iter().map(|tab| &tab.line))),
        )
    }

    /// The graphic design of a generated part row. Ordinary contents
    /// entries use the regular paragraph lines directly.
    pub fn contents_design(&self) -> Option<&ContentsDesign> {
        self.generated.as_ref()?.design.as_deref()
    }

    /// The text a renderer draws, including any title, substitutions
    /// and printed folio in a designed contents row. [Self::lines]
    /// retains its single flow reservation and line identity.
    pub fn painted_lines(&self) -> &[PlacedLine] {
        self.contents_design().map_or(&self.lines, |d| &d.lines)
    }

    /// Occupied rectangle on the physical sheet. A turned resource
    /// keeps its internal lines, cells and images in the upright frame.
    pub fn page_bounds(&self) -> Rect {
        self.transform.bounds(self.bounds)
    }
    /// Physical bounds including glyph ink, pictures and caption bands outside the reserved box.
    pub fn paint_bounds(&self) -> Rect {
        let base = self
            .contents_design()
            .map_or(self.bounds, |design| design.elements.iter().fold(self.bounds, |rect, e| rect.union(e.bounds)));
        let base = match self.object.as_deref() {
            Some(Object::Image(img)) => {
                let labels = img.labels.as_ref().and_then(|l| l.paint_bounds(img.bounds.origin()));
                labels.map_or(base, |r| base.union(r)).union(img.bounds)
            }
            _ => base,
        };
        let base = self.caption_background.as_deref().map_or(base, |(area, _)| base.union(*area));
        let with_lines = self.painted_lines().iter().map(PlacedLine::paint_bounds).fold(base, Rect::union);
        let painted = self.callout.as_ref().map_or(with_lines, |frame| {
            let outer = frame.art.as_ref().map_or(with_lines, |art| art.paint_bounds(with_lines));
            let header = frame.header.iter().map(PlacedLine::paint_bounds).fold(outer, Rect::union);
            if let Some(tab) = &frame.label {
                let raised = header.union(tab.bounds).union(tab.line.paint_bounds());
                tab.rule.map_or(raised, |(rule, _)| raised.union(rule))
            } else {
                header
            }
        });
        self.transform.bounds(painted)
    }
}

/// A line or image independent of the main reading order.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Decoration {
    /// Text in a running header or footer.
    Text(PlacedLine),
    /// Rule, column separator or solid area.
    Fill(Rect, Color),
    /// A decorative image.
    Image(Image),
    /// Paths of a design, painted in order.
    Drawing(Arc<[crate::paint::Shape]>),
}

/// A rectangular or contoured region that shortens the lines beside it.
/// Coordinates use reading order, including for mirrored pages.
#[derive(Clone, Debug, PartialEq)]
pub struct TextExclusion {
    /// Index of the owner in the page's fragments.
    pub fragment: usize,
    /// True at the end of the line, false at the start.
    pub end: bool,
    /// Space taken across the column including the gap, in layout pixels.
    pub width: f64,
    /// Clearance between the object and the text beside it.
    pub gap: f64,
    /// The optional outline of the picture, before clearance.
    pub contour: Option<Box<TextContour>>,
}

/// Outline for text wrapping around an image.
#[derive(Clone, Debug, PartialEq)]
pub struct TextContour {
    /// Unexpanded bands relative to the column start and the object's top.
    pub spans: Box<[Rect]>,
    /// Additional margin on every side of each band.
    pub margin: f64,
    /// If set, round insets up to this multiple in layout pixels.
    pub quantum: Option<f64>,
}

/// A principal text frame. Columns are listed in reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// Reading-order band on this page. A spanning item closes its band.
    pub band: usize,
    /// True if this frame spans the full measure of the page's text area.
    pub spanning: bool,
    /// This slot accepts side floats only. The principal text never
    /// advances into it. A side column with role `text` remains false.
    pub reserved_for_floats: bool,
    /// Objects that take space from lines in this column.
    pub exclusions: Box<[TextExclusion]>,
    /// Zero-based index within the page.
    pub index: usize,
    /// Maximum area on this page.
    pub bounds: Rect,
    /// Text area after reservations and final-column balancing.
    pub flow_bounds: Rect,
    /// Depth consumed from the flow origin, including collapsed
    /// spaces retained when a heading moves to the next column.
    /// A grid snap can consume more than the last visible line.
    pub used: f64,
    /// Indices in the owning page's fragment array.
    pub fragments: Arc<[usize]>,
}

/// Position of a page in the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRole {
    /// Content page.
    Body,
    /// An inserted separator or parity blank. See [Page::blank_reason].
    Blank,
    /// Cover.
    Cover,
}

/// Purpose of an intentionally empty page in physical book order.
/// An ordinary empty page after a final break has no padding reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlankReason {
    /// A mandatory separator belonging to the preceding chapter.
    Forced,
    /// Padding for the requested side of the next page.
    Parity,
}

/// A stack of footnotes or endnotes in one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteArea {
    /// Principal frame in reading order.
    pub column: usize,
    /// Full reserved band in page coordinates.
    pub bounds: Rect,
    /// Indices of the definitions in the page fragment array.
    pub fragments: std::ops::Range<usize>,
    /// Separator, as the same fill included in the page decorations.
    pub rule: Option<(Rect, Color)>,
}

/// Provenance of an item of furniture, independent of its position.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecorationSource {
    /// Header and optional design element identifier.
    Header(Option<Arc<str>>),
    /// Footer and optional design element identifier.
    Footer(Option<Arc<str>>),
    /// Background or rule in the opening design.
    Part(Option<Arc<str>>),
    /// Separator between consecutive columns.
    ColumnRule,
    /// Separator above the note area.
    NoteRule,
    /// Number of a line of verse or text, in the margin beside it.
    LineNumber,
    /// "Continued" at the foot of a box that goes on elsewhere.
    Onward,
    /// Decoration of the page template.
    Template {
        /// Design element identifier, if any.
        id: Option<Arc<str>>,
        /// Painted over the frames, and not between the ones behind the
        /// page and the others.
        over: bool,
    },
}

/// Source of a page's effective header or footer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunningOwner {
    /// Document defaults or authored top-level slot.
    Document,
    /// Zero-based index of the style overriding this slot.
    Heading(usize),
    /// JSON pointer to the slot, accounting for template inheritance. For
    /// the decoration of a template, the pointer to the element.
    Template(Arc<str>),
}

/// Kind of authored element. A rule stays distinct from a filled box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningKind {
    /// One or more positioned lines.
    Text,
    /// An embedded picture.
    Image,
    /// A filled rectangle.
    Box,
    /// A horizontal or vertical line.
    Rule,
    /// Paths with solid or graded inks.
    Drawing,
}

/// Semantic content of a standalone section design. The page's hidden
/// heading remains the document anchor. Text ranges here belong to the
/// resolved design string, separate from the chapter's Markdown offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SectionContent {
    /// A visible rendering of the opening heading and its original level.
    Heading(u8, Arc<crate::markup::Text>),
    /// Authored text with inline marks, before wrapping and hyphenation.
    Paragraph(Arc<crate::markup::Text>),
    /// A meaningful picture and its alternative text. The corresponding
    /// image is stored in the element's decoration range.
    Figure(Arc<str>),
}

/// A single running design element in page coordinates. A wrapped
/// paragraph owns all of its lines, including lines crossing a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct RunningElement {
    /// Header, footer or template decoration with the optional element ID.
    pub source: DecorationSource,
    /// Winning slot, independent of the page's chapter title.
    pub owner: RunningOwner,
    /// Index in the original slot, including disabled siblings.
    pub ordinal: usize,
    /// Authored design primitive.
    pub kind: RunningKind,
    /// Element box before horizontal text alignment.
    pub bounds: Rect,
    /// Connector marks are drawn after the line in the same decoration.
    pub(crate) markers: Option<Arc<[ConnectorMark]>>,
    /// Clip this element's ink to its box.
    pub clip: bool,
    /// Fill, outline and rounded corners of a box.
    pub panel: Option<Arc<super::BoxPaint>>,
    /// The whole text, when it did not fit.
    pub cut: Option<Arc<super::CutText>>,
    /// Box of the initial of a text, which is its first line.
    pub(crate) initial: Option<Rect>,
    /// Reading role on an independent section opener, when applicable.
    pub content: Option<Arc<SectionContent>>,
    /// Address that the element opens.
    pub href: Option<Arc<str>>,
    /// Opacity, mixing, turn, clip and mask, if any.
    pub effect: Option<Arc<crate::paint::Effect>>,
    /// Half-open range into [Page::decorations] in paint order.
    pub decorations: Range<usize>,
}

impl DecorationSource {
    /// Identifier of the design element that draws it.
    pub fn element(&self) -> Option<&Arc<str>> {
        match self {
            Self::Header(id) | Self::Footer(id) | Self::Part(id) | Self::Template { id, .. } => id.as_ref(),
            _ => None,
        }
    }
    /// Decoration of the page template, under or over the frames.
    pub(crate) fn is_template(&self, painted_over: bool) -> bool {
        matches!(self, Self::Template { over, .. } if *over == painted_over)
    }
    /// The slot it was written in, for a message.
    pub(crate) fn slot(&self) -> &'static str {
        match self {
            Self::Header(_) => "header",
            Self::Template { .. } => "page decoration",
            _ => "footer",
        }
    }
}

impl RunningElement {
    /// JSON pointer in this edition's resolved configuration. The path
    /// stays attached to the originating style or template on later pages.
    pub fn config_path(&self) -> String {
        let slot = match self.source {
            // The decoration keeps the place where each element was written.
            DecorationSource::Template { .. } => {
                return if let RunningOwner::Template(path) = &self.owner { path.to_string() } else { String::new() };
            }
            DecorationSource::Header(_) => "header",
            _ => "footer",
        };
        let i = self.ordinal;
        match &self.owner {
            RunningOwner::Document => format!("/{slot}/elements/{i}"),
            RunningOwner::Heading(n) => format!("/headingStyles/{n}/{slot}/elements/{i}"),
            RunningOwner::Template(path) => format!("{path}/elements/{i}"),
        }
    }
}

/// Styled heading responsible for the page's section settings.
/// The chapter title can come from a different, higher-level heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingSection {
    /// Source heading, even when it takes no visible space.
    pub block: BlockId,
    /// Heading level of the opener.
    pub level: u8,
    /// Authored identifier in the heading style table.
    pub style: Arc<str>,
    /// Zero-based index in this snapshot's ordered heading styles.
    pub index: usize,
    /// A heading of any depth closes this section.
    pub until_heading: bool,
}

/// The part in effect on a page. An opening and its running marks
/// share the same record, including the identity of the source fence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Opening fence, including for a part with no separate page.
    pub block: BlockId,
    /// Physical divider page. Hidden parts start at the next placed block.
    pub opening: Option<usize>,
    /// Author's spelling, preserving scripts and Roman numerals.
    pub number: Arc<str>,
    /// Trimmed title, without the number.
    pub title: Arc<str>,
    /// UTF-16 interval relative to the opening block. A missing title
    /// maps to the whole fence. Use [super::Snapshot::part_title_source]
    /// to resolve it to both coordinate systems in this revision.
    pub title_range: Range<usize>,
    /// Palette identifier to normalized hex value, in lexical order.
    pub palette: std::collections::BTreeMap<Arc<str>, Arc<str>>,
    /// Optional named style used by this part.
    pub style: Option<Arc<str>>,
}

/// Positioned divider artwork. Its heading lives in the page fragment
/// array, outside column flow. Element geometry is in the same local
/// coordinates as that fragment. Apply its transform once for the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct PartBand {
    /// Index of the heading in [Page::fragments].
    pub fragment: usize,
    /// Logical number and title, independent of decorative substitutions.
    pub text: crate::markup::Text,
    /// Author's element order, including empty title boxes.
    pub elements: Arc<[PartElement]>,
}

/// A positioned element in an opening or a contents design.
#[derive(Clone, Debug, PartialEq)]
pub struct PartElement {
    /// Optional authored or synthesized identifier.
    pub id: Option<Arc<str>>,
    /// Full box before alignment of the text within it.
    pub bounds: Rect,
    /// The box behind a text.
    pub panel: Option<Arc<super::BoxPaint>>,
    /// Address that the element opens.
    pub href: Option<Arc<str>>,
    /// Opacity, mixing, turn, clip and mask, if any.
    pub effect: Option<Arc<crate::paint::Effect>>,
    /// The field of the front matter that a text prints on its own.
    pub(crate) metadata: Option<&'static str>,
    /// The look of a text without words, or with words of several looks.
    pub(crate) base: Option<Arc<crate::TextStyle>>,
    /// Contents in the opening band.
    pub content: PartContent,
}

impl PartElement {
    /// What it paints apart from its words.
    pub(crate) fn ink(&self) -> Option<Decoration> {
        match &self.content {
            PartContent::Text { .. } => Some(Decoration::Drawing(self.panel.as_ref()?.drawn(self.bounds).into())),
            PartContent::Box(c) | PartContent::Rule(c) => (c.a > 0).then_some(Decoration::Fill(self.bounds, *c)),
            PartContent::Panel(paint) => Some(Decoration::Drawing(paint.drawn(self.bounds).into())),
            PartContent::Drawing(shapes) => Some(Decoration::Drawing(shapes.clone())),
            PartContent::Image(image) => Some(Decoration::Image((**image).clone())),
        }
    }
}

/// A leader between the two ends of a designed contents row. A
/// logical space replaces this decorative run for text readers.
#[derive(Clone, Debug, PartialEq)]
pub struct PartLeader {
    /// UTF-8 byte position of the space in the single line.
    pub at: usize,
    /// Fitted characters, empty if disabled or fewer than three fit.
    pub text: Arc<str>,
}

/// Geometry and paint of an opening design.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PartContent {
    /// Range of lines in the heading, in logical order.
    Text {
        /// Half-open range into [Fragment::painted_lines].
        lines: Range<usize>,
        /// Present only on an element containing a leader field.
        leader: Option<PartLeader>,
        /// The whole label, when it did not fit.
        cut: Option<Arc<super::CutText>>,
        /// Whether the text is cut at the bounds of the element.
        clip: bool,
    },
    /// Solid background.
    Box(Color),
    /// Box with round corners, a border or a gradient.
    Panel(Arc<super::BoxPaint>),
    /// Paths of the design, painted in order.
    Drawing(Arc<[crate::paint::Shape]>),
    /// Solid horizontal or vertical rule.
    Rule(Color),
    /// Picture of the publication, in the coordinates of the element.
    Image(Arc<Image>),
}

/// One printed marginal number and the exact row it labels. All indexes
/// are zero based, including `line` after a page or column break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineNumberMark {
    /// Value in the sequence, before formatting.
    pub number: i64,
    /// The text printed in the margin.
    pub label: Arc<str>,
    /// Index into `Page::columns`.
    pub column: usize,
    /// Index into `Page::fragments`.
    pub fragment: usize,
    /// Index into the fragment's `lines`, including any marker rows.
    pub line: usize,
}

/// An immutable page. Page and fragment coordinates use the physical
/// document DPI and are independent of zoom, raster backend or viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Zero-based physical index.
    pub index: usize,
    /// Logical page number, after numbering resets.
    pub number: i64,
    /// Effective numbering format for this page, after any restart.
    pub number_format: Arc<str>,
    /// Formatted folio.
    pub label: Arc<str>,
    /// Page purpose.
    pub role: PageRole,
    /// Cause of a blank inserted by pagination. A forced separator is
    /// distinct from an additional page needed to align the opening.
    pub blank_reason: Option<BlankReason>,
    /// Heading section in force for this page's running elements.
    pub section: Option<Arc<HeadingSection>>,
    /// Section at the head of the page, whose layout the page takes. It
    /// differs from `section` when another one starts further down.
    pub opening_section: Option<Arc<HeadingSection>>,
    /// Current part, including inherited titles on following pages.
    pub part: Option<Arc<Part>>,
    /// One heading and its physical elements on the divider sheet only.
    pub part_band: Option<Arc<PartBand>>,
    /// Design on the back of a divider sheet, with its lines. Its ink is
    /// among the decorations.
    pub(crate) part_back: Option<Arc<(Vec<PartElement>, Vec<PlacedLine>)>>,
    /// Visible heading designs, ordered by owning fragment index.
    pub heading_bands: Arc<[super::HeadingBand]>,
    /// Placed template, if this is a fixed page or part of a spread.
    pub composed: Option<Arc<super::ComposedPage>>,
    /// Full physical sheet. Its origin is the origin of page coordinates.
    pub bounds: Rect,
    /// Finished page on this sheet.
    pub trim: Rect,
    /// Clipping boundary for artwork, including any bleed.
    pub bleed: Rect,
    /// Holes in the leaf and its outline. None for a plain trimmed page.
    pub die_cut: Option<Arc<super::DieCut>>,
    /// Shapes of the emboss and deboss dies.
    pub plates: Arc<[super::ReliefPlate]>,
    /// Paper of the `:::paper` run the page belongs to.
    pub paper: Option<Arc<super::Paper>>,
    /// Registration and folding settings, shared between pages.
    pub cut_lines: Option<Arc<crate::CutLines>>,
    /// Writing direction of its text, which a section can change.
    pub writing: crate::WritingMode,
    /// Usable content area between the margins.
    pub content: Rect,
    /// Background fill.
    pub background: Color,
    /// Principal frames.
    pub columns: Arc<[Column]>,
    /// Logical fragments on this page.
    pub fragments: Arc<[Fragment]>,
    /// Note bands in reading order, including their separator geometry.
    pub note_areas: Arc<[NoteArea]>,
    /// Page furniture. These objects are excluded from normal text selection.
    pub decorations: Arc<[Decoration]>,
    /// One source for every decoration, in the same order.
    pub decoration_sources: Arc<[DecorationSource]>,
    /// The rows labelled by the line-number decorations, in paint order.
    pub line_number_marks: Arc<[LineNumberMark]>,
    /// Visible header and footer elements grouped in design order.
    pub running: Arc<[RunningElement]>,
    /// Font changes or missing glyphs in the running heads and folios.
    pub running_font_issues: Arc<[crate::quality::RunningFontIssue]>,
}

impl Page {
    /// Map this sheet to the axes of a 1.x template, as
    /// [crate::PageStyle::page_to_flow] does for the pages of the document.
    pub fn flow_axes(&self, style: &crate::PageStyle) -> crate::Transform {
        crate::PageStyle::axes(self.writing, style.mirrored_flow, self.trim)
    }
    /// Editorial elements of a standalone section page, in authored order.
    /// The page's only visible heading occurs once in this sequence. A page
    /// with ordinary running furniture yields an empty iterator.
    pub fn section_content(&self) -> impl Iterator<Item = (&RunningElement, &SectionContent)> + Clone {
        self.running.iter().filter_map(|element| Some((element, element.content.as_deref()?)))
    }
    /// Resolve a decoration index to its running element. Column rules,
    /// note separators and part backgrounds have no such owner.
    pub fn running_at(&self, index: usize) -> Option<&RunningElement> {
        let i = self.running.partition_point(|e| e.decorations.end <= index);
        self.running.get(i).filter(|e| e.decorations.contains(&index))
    }
    /// The part introduced by this page. Inherited running titles and
    /// hidden marks are available separately in [Page::part].
    pub fn part_opener(&self) -> Option<&Part> {
        self.part.as_deref().filter(|part| part.opening == Some(self.index))
    }
    /// Crop and fold marks in drawing order, absent on a trimmed page.
    pub fn crop_marks(&self) -> impl Iterator<Item = crate::CropMark> + '_ {
        self.cut_lines.iter().flat_map(|m| m.segments(self.trim))
    }
    /// Reserved figures and tables in placement order.
    pub fn floats(&self) -> impl Iterator<Item = &Fragment> {
        self.fragments.iter().filter(|f| f.floating && !matches!(f.role, Role::Note(_)))
    }
    /// Notes in reading order. A long definition may continue in another frame.
    pub fn notes(&self) -> impl Iterator<Item = &Fragment> {
        self.fragments.iter().filter(|f| matches!(f.role, Role::Note(_)))
    }
    /// Traverse the original fragment lines in logical order. To also
    /// include callout titles and labels, use [Self::positioned_lines].
    pub fn lines(&self) -> impl Iterator<Item = (&Fragment, &PlacedLine)> {
        self.reading_fragments().flat_map(|(_, f)| f.lines.iter().map(move |l| (f, l)))
    }
    /// Iterate over the addressable text of this page, including callout
    /// fields. The returned line identifiers index [crate::Snapshot::line].
    pub fn positioned_lines(&self) -> impl Iterator<Item = (crate::LineId, &PlacedLine)> {
        self.reading_fragments().flat_map(move |(fragment, f)| {
            let location = crate::Location { page: self.index, fragment };
            f.positioned_lines().enumerate().map(move |(line, placed)| (crate::LineId { location, line }, placed))
        })
    }

    /// Lines set with natural word spaces because the required justification
    /// would have exceeded three times the normal space. Includes the source
    /// fragment, placed line and required ratio in reading order.
    pub fn ragged_lines(&self) -> impl Iterator<Item = (&Fragment, &PlacedLine, f64)> {
        self.lines().filter_map(|(f, l)| Some((f, l, l.line.ragged_space_ratio?)))
    }

    /// Query only fragments intersecting a rectangular viewport.
    pub fn visible(&self, region: Rect) -> impl Iterator<Item = &Fragment> {
        self.fragments.iter().enumerate().filter_map(move |(i, f)| {
            (f.paint_bounds().intersects(region)
                || self.heading_band(i).is_some_and(|band| band.paint_bounds().intersects(region)))
            .then_some(f)
        })
    }
    /// Image placements with their mapping to the sheet. Includes cell
    /// images, heading artwork and page decorations, in fragment then decoration order.
    pub fn image_placements(&self) -> impl Iterator<Item = (Transform, &Image)> {
        self.fragments
            .iter()
            .enumerate()
            .flat_map(|(i, f)| {
                let (own, table) = match f.object.as_deref() {
                    Some(Object::Image(img)) => (Some(img), None),
                    Some(Object::Table(t)) => (None, Some(t)),
                    _ => (None, None),
                };
                let cells = table.into_iter().flat_map(|t| t.cells.iter()).filter_map(|c| c.image.as_deref());
                let art =
                    self.heading_band(i).into_iter().flat_map(|band| band.elements.iter()).filter_map(|e| {
                        match &e.content {
                            super::HeadingContent::Image(img) => Some(img.as_ref()),
                            _ => None,
                        }
                    });
                let boxed = f.callout.iter().filter_map(|c| c.art.as_deref()).flat_map(super::CalloutArt::images);
                let symbols = f.positioned_lines().flat_map(PlacedLine::symbols);
                let symbols = symbols.map(|(at, img)| (at.then(f.transform), img));
                let own = own.into_iter().chain(cells).chain(boxed).chain(art);
                own.map(|img| (f.transform, img)).chain(symbols)
            })
            .chain(self.decorations.iter().filter_map(|d| match d {
                Decoration::Image(img) => Some((Transform::IDENTITY, img)),
                _ => None,
            }))
    }
    /// Main image of each figure, in fragment coordinates.
    pub fn images(&self) -> impl Iterator<Item = &Image> {
        self.fragments.iter().filter_map(|f| match f.object.as_deref() {
            Some(Object::Image(v)) => Some(v),
            _ => None,
        })
    }
    /// Placed tables on this page.
    pub fn tables(&self) -> impl Iterator<Item = &Table> {
        self.fragments.iter().filter_map(|f| match f.object.as_deref() {
            Some(Object::Table(v)) => Some(v),
            _ => None,
        })
    }
}

/// A pair of facing pages. The first page or last page can be unpaired.
#[derive(Clone, Copy, Debug)]
pub struct Spread<'a> {
    /// Physical left page.
    pub left: Option<&'a Page>,
    /// Physical right page.
    pub right: Option<&'a Page>,
}

/// A fragment's address inside one particular snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    /// Page index.
    pub page: usize,
    /// Index in Page::fragments.
    pub fragment: usize,
}
