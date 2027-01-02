//! Placed pages refer to the same physical fragments and original
//! blocks as ordinary flow. Offsets are resolved through the snapshot,
//! so a retained page can survive edits before the owning fence.
use super::{Fragment, Location, Page, PlacedLine, VisualDocument};
use crate::{BlockId, Point, Rect, SourceRange, Transform, markup::Attributes};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// A named text field painted with a frame, separate from the story.
/// Title line indices are zero-based and local to this snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameText {
    /// Text on the tab above or below the box.
    Label,
    /// One visible line of the title.
    Title(usize),
}
impl FrameText {
    /// The corresponding key for [VisualDocument::frame_attribute].
    pub fn attribute(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Title(_) => "title",
        }
    }
}

/// A filled or stroked surface in unrotated page coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSurface {
    /// Physical bounds before the frame rotation.
    pub bounds: Rect,
    /// Background and border.
    pub paint: super::BoxPaint,
    /// A line to write on, and not a part of the box.
    pub rule: bool,
}
/// A named frame's decoration. Apply [ComposedFrame::transform]
/// to surfaces and [ComposedFrame::content_transform] to lettering.
/// Tab padding stays fixed while fitted letters become smaller.
#[derive(Clone, Debug, PartialEq)]
pub struct FramePanel {
    /// Background, outline, stripe and tab, in stacking order.
    pub surfaces: Arc<[FrameSurface]>,
    /// Tab wording, with its own face and position.
    pub label: Option<PlacedLine>,
    /// The box of the tab, on the axes of [Self::surfaces]. A tab that is
    /// part of the outline has no surface of its own.
    pub tab: Option<Rect>,
    /// Title lines, before the first block in this frame.
    pub title: Arc<[PlacedLine]>,
    /// The title was printed where the story began, and stands here again. It
    /// is no part of the text.
    pub repeated: bool,
    /// The fence that gives the label and the title. It stands on another
    /// page when a story came from there before anything of it was printed.
    pub fence: Option<BlockId>,
}

impl FramePanel {
    /// The plain greedy 1.x title path includes the space consumed at a
    /// wrapped word boundary. Keep this separator out of the glyphs.
    pub fn exchange_title_text(&self, index: usize) -> Option<std::borrow::Cow<'_, str>> {
        let line = &self.title.get(index)?.line;
        if !line.rtl
            && !line.hyphenated
            && self.title.get(index + 1).is_some_and(|l| l.line.plain.start > line.plain.end)
        {
            Some(std::borrow::Cow::Owned(format!("{} ", line.text)))
        } else {
            Some(std::borrow::Cow::Borrowed(&line.text))
        }
    }
}

/// A continuation marker's reservation in a frame. A long printed
/// folio may need more lines than the initial estimate. The original
/// reservation stays fixed so the body break does not move.
#[derive(Clone, Debug, PartialEq)]
pub struct ContinuationMark {
    /// Index in [ComposedPage::frames].
    pub frame: usize,
    /// True for a reference to the preceding frame, false for the next.
    pub incoming: bool,
    /// The words as the template writes them, if they name a page.
    pub template: Option<Arc<str>>,
    /// Range of final painted lines in [ComposedFrame::marks].
    pub lines: Range<usize>,
    /// Reserved area, before [ComposedFrame::content_transform].
    pub bounds: Rect,
}

/// A layer of a page. See [Page::layers].
pub(crate) enum Layer<'a> {
    /// The decoration of the template, under its frames or over them.
    Template(bool),
    /// The box of a frame, with its tab and its title.
    Panel(&'a ComposedFrame, &'a FramePanel),
    /// Index in [Page::fragments].
    Fragment(usize),
    /// The lines that say that the story of a frame goes on elsewhere.
    Marks(&'a ComposedFrame),
    /// The other half of a frame that crosses the spine. The page that
    /// owns the frame has its words.
    Facing(&'a ComposedFrame),
}

/// One frame on a composed sheet. A continuation has its own identity.
/// Geometry uses document pixels at the page resolution, before zoom.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposedFrame {
    /// Opaque identifier local to this chapter. Both views of a frame
    /// across the fold have the same id. Use [Self::name] for its slot.
    pub id: Arc<str>,
    /// Effective name, including any module prefix or repeated grid index.
    pub name: Arc<str>,
    /// JSON pointer of the design declaration in the original configuration.
    pub config_path: Arc<str>,
    /// Frame appearance, if any.
    pub style: Option<Arc<str>>,
    /// Opening source marker for a story delivered by a frame fence.
    pub fence: Option<BlockId>,
    /// Present only on the facing view of a frame crossing the spine.
    /// Translate the owning page's physical ink by this amount. Only
    /// the owner has logical columns and fragments.
    pub facing: Option<Point>,
    /// Frame in page coordinates before rotation.
    pub rect: Rect,
    /// The box that the template draws, if the content of the page changed
    /// it. On the axes of [Self::rect].
    pub declared: Option<Rect>,
    /// Actual physical axes used for text and hit testing.
    pub writing: crate::WritingMode,
    /// Clockwise rotation in degrees.
    pub rotate: f64,
    /// Mapping from unturned page coordinates to the final page.
    pub transform: Transform,
    /// Drawing layer. Ties are settled by the page paint order.
    pub layer: f64,
    /// A pushing frame requests wrapping around its pictures. A missing
    /// silhouette is reported in the snapshot's diagnostics.
    pub contour_wrap: bool,
    /// The text of the other frames goes round this one.
    pub pushes: bool,
    /// The frame takes no room on this sheet: it holds nothing of what goes
    /// on in it, or it follows a frame that was cut.
    pub collapsed: bool,
    /// What the pictures in it were reduced to, if they were.
    pub picture_scale: Option<f64>,
    /// Applied text fitting factor, one at the authored size.
    pub scale: f64,
    /// Tab, title and shape geometry. See [FramePanel] for the two transforms.
    pub panel: Option<Arc<FramePanel>>,
    /// Mapping for line and column geometry, including fitting and rotation.
    pub content_transform: Transform,
    /// Repeated continuation furniture. Excluded from the source and reading order.
    pub marks: Arc<[PlacedLine]>,
    /// Unaccommodated depth in document pixels.
    pub overflow: f64,
    /// Previous frame in a threaded story, if content crossed the boundary.
    pub continued_from: Option<Arc<str>>,
    /// Chapter of a predecessor outside the receiving frame's chapter.
    pub continued_from_chapter: Option<usize>,
    /// Next frame receiving actual content.
    pub continues_to: Option<Arc<str>>,
    /// Chapter of a successor outside the sending frame's chapter.
    pub continues_to_chapter: Option<usize>,
    /// Indices in [Page::columns], in logical order.
    pub columns: Range<usize>,
    /// Indices in [Page::fragments], including any nested content.
    pub fragments: Range<usize>,
}
impl Fragment {
    /// Inner text in the field order of the 1.x resource record.
    /// The separate caption and note arrays precede cell text in the
    /// record even when the ink of the table sits above the caption.
    /// This does not change rendering order or the page's reading order.
    pub fn exchange_resource_lines(&self) -> impl Iterator<Item = &PlacedLine> {
        use super::LineRole;
        let lines = &self.lines;
        lines
            .iter()
            .filter(|l| l.role == LineRole::Caption)
            .chain(lines.iter().filter(|l| l.role == LineRole::ResourceNote))
            .chain(lines.iter().filter(|l| matches!(l.role, LineRole::Cell(..))))
    }
    /// Logical placeholder of a frame resource in the 1.x exchange VDT.
    /// Pass the transform returned by [ComposedFrame::exchange_on]
    /// and the containing rectangle from [Page::fragment_flow_box].
    /// The line includes captions and notes. Native readers can still
    /// address each line, table cell and inner image separately.
    pub fn exchange_resource_line(&self, axes: Transform, column: Rect) -> Option<Rect> {
        let body = match self.object.as_deref()? {
            super::Object::Comic(c) => c.sheet().frame,
            super::Object::Image(image) => image.bounds,
            super::Object::Table(table) => table.bounds,
            super::Object::Vector { bounds, .. } => *bounds,
        };
        let flow = axes.bounds(self.bounds);
        Some(Rect::new(axes.bounds(column).x, flow.y, body.width, flow.height))
    }
}
impl ComposedFrame {
    /// Borrow the native glyphs of a tab or title line. Apply
    /// [Self::content_transform] to the returned line's positions.
    pub fn panel_line(&self, field: FrameText) -> Option<&PlacedLine> {
        let panel = self.panel.as_ref()?;
        match field {
            FrameText::Label => panel.label.as_ref(),
            FrameText::Title(i) => panel.title.get(i),
        }
    }
    /// Axis-aligned extent of the fitted and turned text on the page.
    pub fn panel_bounds(&self, field: FrameText) -> Option<Rect> {
        Some(self.content_transform.bounds(self.panel_line(field)?.advance_bounds()))
    }
    /// Hit test the actual rotated advance boxes of a title or tab in
    /// physical page coordinates. Padding and empty corners are excluded.
    pub fn panel_hit(&self, point: Point) -> Option<FrameText> {
        let panel = self.panel.as_ref()?;
        let local = self.content_transform.inverse()?.apply(point);
        if let Some(i) = panel.title.iter().rposition(|line| line.advance_bounds().contains(local)) {
            return Some(FrameText::Title(i));
        }
        panel.label.as_ref()?.advance_bounds().contains(local).then_some(FrameText::Label)
    }
    /// Map physical, unrotated line coordinates to the logical box
    /// used by the 1.x exchange VDT on a page with the supplied axes.
    /// The second result is the rotation of the exchange frame. Native
    /// renderers already have physical axes and use the fragments directly.
    pub fn exchange_axes(&self, page: crate::WritingMode) -> (Transform, f64) {
        self.axes_about(page, self.rect.center())
    }

    fn axes_about(&self, page: crate::WritingMode, c: Point) -> (Transform, f64) {
        if self.writing.vertical() == page.vertical() {
            return (Transform::IDENTITY, self.rotate);
        }
        let sign = if self.writing.vertical() { 1. } else { -1. };
        let map = Transform([0., -sign, sign, 0., c.x - sign * c.y, c.y + sign * c.x]);
        (map, self.rotate + sign * 90.)
    }
    /// Map physical positions into an exchange frame, including a
    /// vertical or mirrored page and any independent frame turn.
    /// Use the actual trim of the containing sheet for foldouts.
    pub fn exchange_on(&self, style: &crate::PageStyle, trim: Rect) -> (Transform, f64) {
        self.exchange_about(style, trim, self.rect.center())
    }

    /// The declared box and the fitted box each turn about their own center.
    pub(crate) fn exchange_about(&self, style: &crate::PageStyle, trim: Rect, c: Point) -> (Transform, f64) {
        let flow = style.page_to_flow(trim);
        let (axes, angle) = self.axes_about(style.writing, c);
        if style.mirrored_flow && self.writing.vertical() {
            // The mirror moves a vertical frame but never reverses its lines.
            return (axes.then(Transform::translation(flow.apply(c) - c)), angle);
        }
        (axes.then(flow), angle)
    }
    /// Map unscaled, physically positioned text in this frame to the
    /// logical 1.x exchange VDT. When fitted text grows back from a
    /// mirrored or vertical start edge, its logical origin stays fixed.
    /// Use [Self::exchange_on] for the outer rectangle and page turn.
    pub fn exchange_content_on(&self, style: &crate::PageStyle, trim: Rect) -> Transform {
        let axes = self.exchange_on(style, trim).0;
        if self.scale == 1. {
            return axes;
        }
        let growth = self.exchange_surface(self.rect);
        let shift = axes.bounds(self.rect).origin() - axes.bounds(growth).origin();
        axes.then(Transform::translation(shift))
    }
    /// Place a fixed surface before text scaling, for export to a 1.x
    /// frame that scales the entire drawing. The result is still in
    /// native axes. Apply [Self::exchange_content_on] for logical axes.
    pub fn exchange_surface(&self, bounds: Rect) -> Rect {
        if self.scale == 1. {
            return bounds;
        }
        let origin = self.rect.origin();
        Rect::new(
            origin.x + (bounds.x - origin.x) / self.scale,
            origin.y + (bounds.y - origin.y) / self.scale,
            bounds.width / self.scale,
            bounds.height / self.scale,
        )
    }
    /// Page-aligned bounding box, including rotation.
    pub fn bounds(&self) -> Rect {
        self.transform.bounds(self.rect)
    }
    /// Test the frame itself, excluding empty corners of its rotated bounds.
    pub fn contains(&self, point: Point) -> bool {
        self.rect.width > 0.
            && self.rect.height > 0.
            && self.transform.inverse().is_some_and(|t| self.rect.contains(t.apply(point)))
    }
}

/// One instance on an authored sheet. Module geometry is independent
/// of the names, rotations and reading order of its constituent frames.
/// A row waiting for a later sheet retains its identity with no box.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposedModule {
    /// Effective name, including any inferred occurrence suffix.
    pub name: Arc<str>,
    /// ID of the reusable template.
    pub template: Arc<str>,
    /// JSON pointer into the source settings.
    pub config_path: Arc<str>,
    /// The module's opening fence in its source chapter.
    pub first: BlockId,
    /// Closing marker or last block before recovery.
    pub last: BlockId,
    /// Custom attributes excluding `template` and `name`.
    pub attrs: Arc<Attributes>,
    pub(crate) sources: Arc<BTreeMap<String, Range<usize>>>,
    /// Page-local physical bounds before clipping. On a spread the
    /// box can be wholly outside this half of the spread.
    pub rect: Option<Rect>,
    /// Containing area in the 1.x sheet's logical flow coordinates,
    /// shared by both halves of a spread.
    pub flow_rect: Option<Rect>,
}

// A long continuation shares the unplaced suffix on every sheet.
// Materializing the remaining definitions on each turn would retain
// a quadratic number of attribute maps and source handles.
#[derive(Debug, PartialEq)]
pub(crate) struct ModuleDirectory {
    pub definitions: Box<[ComposedModule]>,
    names: BTreeMap<Arc<str>, usize>,
}
impl ModuleDirectory {
    pub fn new(definitions: Box<[ComposedModule]>) -> Self {
        let names = definitions.iter().enumerate().map(|(i, m)| (m.name.clone(), i)).collect();
        Self { definitions, names }
    }
}
#[derive(Debug, Clone)]
pub(crate) struct ModuleWindow {
    pub source: Arc<ModuleDirectory>,
    pub first: usize,
    pub placed: Box<[ComposedModule]>,
}
impl ModuleWindow {
    fn iter(&self) -> impl DoubleEndedIterator<Item = &ComposedModule> {
        self.placed.iter().chain(&self.source.definitions[self.first + self.placed.len()..])
    }
}
impl PartialEq for ModuleWindow {
    fn eq(&self, other: &Self) -> bool {
        if self.first == other.first
            && self.placed.len() == other.placed.len()
            && Arc::ptr_eq(&self.source, &other.source)
        {
            self.placed == other.placed
        } else {
            self.iter().eq(other.iter())
        }
    }
}

/// The chapter host takes the source envelopes. The affected blocks
/// also let us distinguish a mark beyond the cut from one on this page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Outbox {
    pub jumps: Vec<serde_json::Value>,
    pub transferred: std::collections::BTreeSet<BlockId>,
}

/// A physical page composed from a template. A spread shares one
/// authored fence between its two facing pages.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposedPage {
    /// Effective design identifier.
    pub template: Arc<str>,
    /// JSON pointer to the design.
    pub config_path: Arc<str>,
    /// Zero-based ordinal of the page fence within its chapter.
    pub index: usize,
    /// Opening page marker.
    pub first: BlockId,
    /// Closing page marker, including a recovered one.
    pub last: BlockId,
    /// Authored page attributes, including label and other custom values.
    pub attrs: Arc<Attributes>,
    /// UTF-16 ranges relative to the opener's start.
    pub(crate) sources: Arc<BTreeMap<String, Range<usize>>>,
    /// Zero for the initial page, then one per continuation sheet.
    pub continuation: usize,
    /// Half in page sequence, zero for verso and one for recto.
    pub half: Option<usize>,
    pub(crate) modules: Option<Box<ModuleWindow>>,
    /// Frames in layout order. Empty frames remain queryable.
    pub frames: Arc<[ComposedFrame]>,
    pub(crate) reservations: Box<[ContinuationMark]>,
    /// Stories addressed to a later chapter composed by the host.
    pub(crate) outgoing: Option<Arc<Outbox>>,
    /// Indices into [Self::frames] from back to front.
    pub paint_order: Arc<[usize]>,
    /// Indices in exchange reading order. Both views keep their frame
    /// address. Use [Self::reading] to skip repeated ink.
    pub reading_order: Arc<[usize]>,
    pub(crate) names: BTreeMap<Arc<str>, usize>,
    pub(crate) limits: BTreeMap<usize, [BlockId; 2]>,
    pub(crate) overflows: Box<[usize]>,
    /// Resolved frame paths before the final pass with access to the fonts.
    pub(crate) paths: Box<[(usize, Arc<crate::paragraph::baseline::Baseline>)]>,
    /// Set when the template has a decoration.
    pub(crate) backdrop: Option<Arc<super::Backdrop>>,
    pub(crate) laid: Arc<super::Laid>,
    /// What the page changed of the drawing of its template, without what
    /// only the finished book tells.
    pub(crate) log: Box<[super::ReflowEvent]>,
    pub(crate) shortfalls: super::Shortfalls,
}
impl ComposedPage {
    /// Frames with a reportable overset, in design order. Consecutive
    /// clipped cells in the same track share one warning on the last cut.
    /// A facing copy always leaves the warning to the physical owner.
    pub fn overflowing_frames(&self) -> impl ExactSizeIterator<Item = &ComposedFrame> {
        self.overflows.iter().map(|&i| &self.frames[i])
    }

    /// Marker reservations on one frame, in paint order. An unknown
    /// frame index or a facing copy has no reservations. The corresponding
    /// final glyphs and baselines are in [ComposedFrame::marks].
    pub fn continuation_marks(&self, frame: usize) -> &[ContinuationMark] {
        let start = self.reservations.partition_point(|m| m.frame < frame);
        let rest = &self.reservations[start..];
        &rest[..rest.partition_point(|m| m.frame == frame)]
    }

    /// Modules in source order. A continuation starts at the first
    /// remaining instance. Deferred instances have no rectangle yet.
    pub fn modules(&self) -> impl DoubleEndedIterator<Item = &ComposedModule> {
        self.modules.iter().flat_map(|m| m.iter())
    }
    /// Only instances assigned to this sheet, in source order. The
    /// returned slice excludes the unplaced suffix on a continuation.
    pub fn placed_modules(&self) -> &[ComposedModule] {
        self.modules.as_ref().map_or(&[], |m| &m.placed)
    }
    /// Number of later instances still waiting for a row. Constant time.
    pub fn pending_module_count(&self) -> usize {
        self.modules.as_ref().map_or(0, |m| m.source.definitions.len() - m.first - m.placed.len())
    }
    /// Find a scoped instance without scanning frames or matching prefixes.
    pub fn module(&self, name: &str) -> Option<&ComposedModule> {
        let view = self.modules.as_ref()?;
        let i = *view.source.names.get(name)?;
        view.placed.get(i.checked_sub(view.first)?).or_else(|| view.source.definitions.get(i))
    }
    /// Find a placed frame by its effective name without rescanning the sheet.
    pub fn frame(&self, name: &str) -> Option<&ComposedFrame> {
        self.frames.get(*self.names.get(name)?)
    }
    /// Frames containing this point, frontmost first. Includes empty boxes.
    pub fn frames_at(&self, point: Point) -> impl Iterator<Item = &ComposedFrame> {
        self.paint_order.iter().rev().filter_map(|&i| self.frames.get(i)).filter(move |f| f.contains(point))
    }
    /// Frames in logical order, independently of stacking.
    pub fn reading(&self) -> impl Iterator<Item = &ComposedFrame> {
        self.reading_order.iter().filter_map(|&i| self.frames.get(i)).filter(|f| f.facing.is_none())
    }
}
impl Page {
    /// Physical index of the other half of an authored spread.
    pub fn facing_page(&self) -> Option<usize> {
        if self.comic().and_then(super::Comic::spread).is_some() {
            return if self.fragments.first()?.last { self.index.checked_sub(1) } else { self.index.checked_add(1) };
        }
        match self.composed.as_ref()?.half? {
            0 => self.index.checked_add(1),
            1 => self.index.checked_sub(1),
            _ => None,
        }
    }

    /// Unturned flow rectangle containing a local fragment. A nested
    /// child starts inside its immediate callout's padding, even when
    /// the column extends further toward the outside of the page.
    pub fn fragment_flow_box(&self, index: usize) -> Option<Rect> {
        let f = self.fragments.get(index)?;
        if self.part_band.as_ref().is_some_and(|band| band.fragment == index) {
            return Some(f.bounds);
        }
        if let Some(parent) = f.parent {
            return Some(self.fragments.get(parent)?.callout.as_ref()?.body);
        }
        Some(self.columns.get(f.column)?.flow_bounds)
    }

    /// True for a fragment within a box that floats, in a band or beside
    /// the text.
    pub(crate) fn boxed_apart(&self, f: &Fragment) -> bool {
        let up = |f: &Fragment| self.fragments.get(f.parent?);
        std::iter::successors(up(f), |f| up(f)).any(|frame| frame.floating && frame.callout.is_some())
    }
    /// True for a fragment in the columns of the text: no float, no note at
    /// the foot and nothing of a composed page.
    pub(crate) fn in_columns(&self, at: usize) -> bool {
        self.composed.is_none()
            && self.fragments.get(at).is_some_and(|f| {
                let foot = matches!(f.role, super::Role::Note(_));
                let foot = foot && self.note_areas.iter().any(|a| a.fragments.contains(&at));
                !f.floating && !foot && !self.boxed_apart(f)
            })
    }

    // Sheet-level notes belong to the page and follow all named frames.
    pub(crate) fn sheet_notes(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.composed.iter().flat_map(|_| self.note_areas.iter().flat_map(|area| area.fragments.clone()))
    }
    fn ordered(&self, paint: bool) -> impl DoubleEndedIterator<Item = (usize, &Fragment)> {
        let flowing = self.composed.is_none().then_some(0..self.fragments.len()).into_iter().flatten();
        let fixed = self.composed.iter().flat_map(move |sheet| {
            let order = if paint { &sheet.paint_order } else { &sheet.reading_order };
            order.iter().flat_map(|&i| sheet.frames[i].fragments.clone())
        });
        flowing.chain(fixed).chain(self.sheet_notes()).filter_map(|i| self.fragments.get(i).map(|f| (i, f)))
    }
    /// What a page is made of, from the bottom up, for the writers whose
    /// objects lie one over another. The rest of the furniture goes last.
    pub(crate) fn layers(&self) -> Vec<Layer<'_>> {
        let Some(sheet) = &self.composed else {
            let fragments = (0..self.fragments.len()).map(Layer::Fragment);
            return std::iter::once(Layer::Template(false)).chain(fragments).chain([Layer::Template(true)]).collect();
        };
        let mut out = vec![];
        let mut under = true;
        for frame in sheet.paint_order.iter().map(|&i| &sheet.frames[i]) {
            if under && frame.layer >= 0. {
                out.push(Layer::Template(false));
                under = false;
            }
            if frame.facing.is_some() {
                out.push(Layer::Facing(frame));
                continue;
            }
            if let Some(panel) = &frame.panel {
                out.push(Layer::Panel(frame, panel));
            }
            out.extend(frame.fragments.clone().map(Layer::Fragment));
            if !frame.marks.is_empty() {
                out.push(Layer::Marks(frame));
            }
        }
        if under {
            out.push(Layer::Template(false));
        }
        out.push(Layer::Template(true));
        out.extend(self.sheet_notes().map(Layer::Fragment));
        out
    }
    /// Physical stacking order with the original fragment indices.
    pub fn painted_fragments(&self) -> impl DoubleEndedIterator<Item = (usize, &Fragment)> {
        self.ordered(true)
    }
    /// Logical order of stories and their columns, retaining fragment indices.
    pub fn reading_fragments(&self) -> impl DoubleEndedIterator<Item = (usize, &Fragment)> {
        self.ordered(false)
    }
    /// Topmost composed frame covering a point, even when it has no text.
    pub fn frame_at(&self, point: Point) -> Option<&ComposedFrame> {
        self.composed.as_ref()?.frames_at(point).next()
    }
    /// Named frame containing this page-local fragment index.
    pub fn frame_of(&self, index: usize) -> Option<&ComposedFrame> {
        let sheet = self.composed.as_ref()?;
        sheet.frames.iter().find(|frame| frame.fragments.contains(&index))
    }
    // The part of this page borrowed by a facing view. Panel shapes
    // and titles are local to the view, while continuation marks are
    // emitted with the original story and its content transform.
    pub(crate) fn repeated_ink(&self, name: &str) -> Option<(&[Fragment], &[PlacedLine])> {
        let frame = self.composed.as_ref()?.frame(name)?;
        Some((self.fragments.get(frame.fragments.clone())?, &frame.marks))
    }
    /// Fragments within a named frame, in reading order.
    pub fn frame_content(&self, name: &str) -> Option<&[Fragment]> {
        let frame = self.composed.as_ref()?.frame(name)?;
        self.fragments.get(frame.fragments.clone())
    }
}
/// One physical view of a logical fragment, in page paint order.
#[derive(Clone, Copy, Debug)]
pub struct ProjectedFragment<'a> {
    /// Canonical address for caret navigation and document queries.
    pub location: Location,
    /// The immutable fragment shared by both sides of a spread.
    pub fragment: &'a Fragment,
    /// Add to owner coordinates to draw on the requested page.
    pub offset: Point,
}

impl VisualDocument {
    /// Page paint order, including content repeated over the spine.
    /// No lines or objects are copied. The fragment still carries its
    /// own rotation and scaling. Apply the offset after that transform.
    pub fn projected_fragments(&self, index: usize) -> Option<impl DoubleEndedIterator<Item = ProjectedFragment<'_>>> {
        let p = self.page(index)?;
        let local = move |i| ProjectedFragment {
            location: Location { page: index, fragment: i },
            fragment: &p.fragments[i],
            offset: Point::ZERO,
        };
        let ordinary = p.composed.is_none().then_some(0..p.fragments.len()).into_iter().flatten().map(local);
        let frames = p.composed.iter().flat_map(move |sheet| {
            sheet.paint_order.iter().flat_map(move |&i| {
                let f = &sheet.frames[i];
                let (owner, original) = if f.facing.is_some() {
                    self.frame_owner(index, &f.name).map_or((p, f), |(other, frame, _)| (other, frame))
                } else {
                    (p, f)
                };
                original.fragments.clone().map(move |k| ProjectedFragment {
                    location: Location { page: owner.index, fragment: k },
                    fragment: &owner.fragments[k],
                    offset: f.facing.unwrap_or(Point::ZERO),
                })
            })
        });
        Some(ordinary.chain(frames).chain(p.sheet_notes().map(local)))
    }

    /// Convert physical owner coordinates to a view of this fragment on
    /// another page. Returns None if that page does not paint the frame.
    pub fn fragment_projection(&self, location: Location, page: usize) -> Option<Transform> {
        let source = self.page(location.page)?;
        source.fragments.get(location.fragment)?;
        if location.page == page {
            return Some(Transform::IDENTITY);
        }
        if source.facing_page() != Some(page) {
            return None;
        }
        let f = source.frame_of(location.fragment)?;
        let (owner, frame, transform) = self.frame_owner(page, &f.name)?;
        if owner.index != location.page || !frame.fragments.contains(&location.fragment) {
            return None;
        }
        Some(transform)
    }

    /// Project and clip an owner's caret, annotation or image bounds
    /// to the visible area of one physical page.
    pub fn projected_bounds(&self, location: Location, page: usize, bounds: Rect) -> Option<Rect> {
        self.fragment_projection(location, page)?.bounds(bounds).intersection(self.page(page)?.bleed)
    }

    /// Resolve a frame to its sole logical owner. The returned transform
    /// takes physical points on the owner to this page. Invert it to
    /// convert a point on the visible repeat before a hit test.
    pub fn frame_owner(&self, index: usize, name: &str) -> Option<(&Page, &ComposedFrame, Transform)> {
        let page = self.page(index)?;
        let frame = page.composed.as_ref()?.frame(name)?;
        let Some(delta) = frame.facing else { return Some((page, frame, Transform::IDENTITY)) };
        let owner = self.page(page.facing_page()?)?;
        let original = owner.composed.as_ref()?.frame(name)?;
        if original.facing.is_some() || original.id != frame.id || owner.facing_page() != Some(index) {
            return None;
        }
        Some((owner, original, Transform::translation(delta)))
    }

    fn linked_frame(&self, chapter: usize, id: &str) -> Option<(&Page, &ComposedFrame)> {
        let &(index, k) = self.chapters.get(chapter)?.frames.as_ref()?.get(id)?;
        let page = self.page(index)?;
        let frame = page.composed.as_ref()?.frames.get(k)?;
        Some((page, frame))
    }
    /// Resolve the next frame and its physical page, including across chapters.
    /// The input is a physical page index and a name local to that page.
    /// Borrows both results from this revision without scanning intervening pages.
    pub fn frame_successor(&self, index: usize, name: &str) -> Option<(&Page, &ComposedFrame)> {
        let page = self.page(index)?.composed.as_ref()?;
        let from = page.frame(name)?;
        self.linked_frame(from.continues_to_chapter.unwrap_or(page.first.chapter), from.continues_to.as_deref()?)
    }
    /// Resolve the previous frame of a placed story. The predecessor
    /// can be on the same page or in an earlier chapter. Even an empty
    /// frame that forwarded a whole story has a physical address.
    pub fn frame_predecessor(&self, index: usize, name: &str) -> Option<(&Page, &ComposedFrame)> {
        let page = self.page(index)?.composed.as_ref()?;
        let to = page.frame(name)?;
        self.linked_frame(to.continued_from_chapter.unwrap_or(page.first.chapter), to.continued_from.as_deref()?)
    }
    /// Full original source of a composed or illustrated page, including its fences.
    pub fn page_source(&self, index: usize) -> Option<SourceRange> {
        let physical = self.page(index)?;
        if physical.comic().is_some() {
            return self.source(physical.fragments.first()?.block);
        }
        let page = physical.composed.as_ref()?;
        let first = self.source(page.first)?;
        Some(SourceRange { end: self.source(page.last)?.end, ..first })
    }
    /// Original source span of a page attribute, excluding quotes.
    pub fn page_attribute(&self, index: usize, key: &str) -> Option<SourceRange> {
        let page = self.page(index)?.composed.as_ref()?;
        self.source_units(page.first, page.sources.get(key)?.clone())
    }
    /// Full original source of a named instance on this sheet.
    pub fn module_source(&self, index: usize, name: &str) -> Option<SourceRange> {
        let m = self.page(index)?.composed.as_ref()?.module(name)?;
        let first = self.source(m.first)?;
        Some(SourceRange { end: self.source(m.last)?.end, ..first })
    }
    /// Original custom attribute value excluding quotes on an instance fence.
    pub fn module_attribute(&self, index: usize, name: &str, key: &str) -> Option<SourceRange> {
        let m = self.page(index)?.composed.as_ref()?.module(name)?;
        self.source_units(m.first, m.sources.get(key)?.clone())
    }
    /// The published tree includes partial paragraphs like the native
    /// frame. A template slot with neither text nor an authored boundary
    /// still has no source of its own.
    pub(crate) fn placed_frame_source(&self, index: usize, name: &str) -> Option<SourceRange> {
        let (page, frame, _) = self.frame_owner(index, name)?;
        let sheet = page.composed.as_ref()?;
        let ordinal = *sheet.names.get(name)?;
        if frame.fragments.is_empty() && !sheet.limits.contains_key(&ordinal) {
            return None;
        }
        sheet.frame_span(ordinal, &page.fragments, &self.document, |id| self.source(id))
    }

    /// Source interval stored on a 1.x exchange frame. A columns group
    /// advances past an original child only on its final line. Before
    /// that, the opening wrapper has a zero-length source, and an
    /// intermediate fragment with no complete child has no frame range.
    /// Use [Self::frame_source] or [Self::line_source] for native editing.
    pub fn exchange_frame_source(&self, index: usize, name: &str) -> Option<SourceRange> {
        let (page, frame, _) = self.frame_owner(index, name)?;
        let index = page.index;
        let mut range = self.placed_frame_source(index, name)?;
        if frame.columns.len() > 1
            && let Some((next, successor)) = self.frame_successor(index, name)
            && let Some(first) = next.frame_content(&successor.name)?.first()
        {
            let here = page.frame_content(name)?;
            if here.last().is_some_and(|last| last.block == first.block) {
                if let Some(full) = here.iter().rev().find(|f| f.block != first.block) {
                    range.end = self.source(full.block)?.end;
                } else if frame.continued_from.is_some() {
                    return None;
                } else {
                    range.end = range.start;
                }
            }
        }
        Some(range)
    }

    /// Source of one authored frame attribute, excluding quotes. Scans
    /// the opening line only when queried. The result belongs to this
    /// revision and carries both UTF-8 bytes and UTF-16 code units.
    /// A default supplied by a style has no range in the manuscript.
    pub fn frame_attribute(&self, index: usize, name: &str, key: &str) -> Option<SourceRange> {
        let frame = self.frame_owner(index, name)?.1;
        if key == "title" && frame.panel.as_ref().is_some_and(|p| p.repeated) {
            return None;
        }
        let id = frame.panel.as_ref().and_then(|p| p.fence).or(frame.fence)?;
        let block = self.block(id)?;
        if !block.attrs.contains_key(key) {
            return None;
        }
        let chapter = self.document.chapter(id.chapter)?;
        crate::composed::attributes(&chapter.source, self.source(id)?, block).ok()?.get(key).copied()
    }
    /// Covering interval of the original blocks in a named frame,
    /// including style delimiters and breaks in its story segment. For
    /// disjoint selections, visit the individual [Self::fragment_source]
    /// or [Self::line_source] ranges of [Page::frame_content].
    pub fn frame_source(&self, index: usize, name: &str) -> Option<SourceRange> {
        let (page, _, _) = self.frame_owner(index, name)?;
        let sheet = page.composed.as_ref()?;
        sheet.frame_span(*sheet.names.get(name)?, &page.fragments, &self.document, |id| self.source(id))
    }
}

impl ComposedPage {
    pub(crate) fn frame_span(
        &self,
        ordinal: usize,
        fragments: &[Fragment],
        doc: &crate::Document,
        source: impl Fn(BlockId) -> Option<SourceRange>,
    ) -> Option<SourceRange> {
        let frame = self.frames.get(ordinal)?;
        let content = fragments.get(frame.fragments.clone())?;
        // The fence of a box that goes on belongs to the frame before.
        let opened = |f: &&Fragment| f.callout.is_none() || f.first_line == 0;
        let mut spans = content.iter().filter(opened).filter_map(|f| {
            let r = source(f.block)?;
            match &f.generated {
                Some(g) => r.units(doc, g.source.clone()),
                None => Some(r),
            }
        });
        let limits = self.limits.get(&ordinal);
        let mut span = match spans.next() {
            Some(s) => s,
            None => source(limits.map(|pair| pair[0]).or(frame.fence)?)?,
        };
        if let Some([first, last]) = limits {
            span.start = span.start.min(source(*first)?.start);
            span.end = span.end.max(source(*last)?.end);
        }
        for r in spans {
            if r.chapter == span.chapter {
                span.start = span.start.min(r.start);
                span.end = span.end.max(r.end);
            }
        }
        Some(span)
    }
}
