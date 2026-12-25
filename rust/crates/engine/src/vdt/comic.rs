//! A physical projection of an illustrated sheet in the VDT. Both
//! leaves of a spread retain the same uncut board and shaped text.
use super::{Fragment, Object, Page};
use crate::comics::{
    Sheet, Side, Spread,
    lettering::{
        LetterPaint,
        sheet::{LetteringView, PlacedBalloon, SheetText},
    },
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
enum Surface {
    Page(Arc<Sheet>),
    Strip(Arc<StripPlacement>, Arc<Sheet>),
    Facing(Arc<Spread>, Side),
}

/// A caption line in the original inline and block axes of a strip.
/// The shaped text and its physical box are in [Fragment::lines].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripLine {
    /// Block-relative box in flow coordinates.
    pub bounds: crate::Rect,
    /// Distance from the block origin to the line baseline.
    pub baseline: f64,
}

/// Number assigned in the same logical sequence as ordinary figures
/// of the named resource type. A strip may be numbered without an ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripNumber {
    /// Resolved resource type.
    pub kind: Arc<str>,
    /// Formatted number, including any chapter prefix.
    pub number: Arc<str>,
    /// Optional reference destination.
    pub id: Option<Arc<str>>,
}

/// Local script placement for an inline or floating strip. The
/// containing [Fragment] owns the caption lines and the actual slot.
/// [Comic::sheet] exposes the same artwork in physical page coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct StripPlacement {
    /// Artwork measured inside the block, before placement on the page.
    pub local: Arc<Sheet>,
    /// Translation from the block origin to the physical page.
    pub offset: crate::Point,
    /// Bounds of the full block in the page's inline and block axes,
    /// before conversion to physical page coordinates.
    pub flow_bounds: crate::Rect,
    /// Lines in caption order. The empty height marker of the original
    /// interchange representation is excluded.
    pub caption: Arc<[StripLine]>,
    /// Caption background relative to the block, before mapping axes.
    pub background: Option<Arc<(crate::Rect, crate::Color)>>,
    /// Image reservation relative to the block in inline and block axes,
    /// including the indentation and any space for a caption above.
    pub slot: crate::Rect,
    /// Whether a nonempty caption precedes the art.
    pub caption_above: bool,
    /// Named or anonymous resource numbering, if requested and valid.
    pub label: Option<StripNumber>,
}

/// The Markdown of the text panels of a comic on one of its pages. These
/// are positions of the whole page, except in a strip, where [Comic::strip]
/// has their translation.
#[derive(Clone, Debug, PartialEq)]
pub struct ComicText {
    /// The panels with text, as the frames of a composed page. Their ranges
    /// index [Self::fragments].
    pub frames: Arc<[super::ComposedFrame]>,
    /// What they hold. On a page it follows the fragment of the comic.
    pub fragments: Arc<[Fragment]>,
}

impl ComicText {
    /// The fragments, for a page where the first of them has this place.
    pub(crate) fn fragments_from(&self, first: usize) -> Vec<Fragment> {
        let mut list = self.fragments.to_vec();
        for f in &mut list {
            f.parent = f.parent.map(|p| p + first);
            if let Some(c) = f.callout.as_mut() {
                let c = Arc::make_mut(c);
                c.children = c.children.start + first..c.children.end + first;
            }
        }
        list
    }
}

/// An illustrated page in physical page coordinates. For the source
/// range of the enclosing fence use the owning [Fragment::block] and
/// [crate::Snapshot::source]. Add its UTF-16 start to local sheet offsets.
#[derive(Clone, Debug, PartialEq)]
pub struct Comic {
    surface: Surface,
    cache: Arc<Cache>,
    text: SheetText,
    // The original panel number indexes this table, even on a half
    // where earlier panels have been clipped away entirely.
    ink: Arc<[Box<[LetterPaint]>]>,
    prose: Option<Arc<ComicText>>,
}

impl Comic {
    pub(crate) fn single(sheet: Sheet, text: SheetText, ink: Vec<Box<[LetterPaint]>>, start: usize) -> Self {
        Self {
            cache: Cache::new(&sheet, start),
            surface: Surface::Page(Arc::new(sheet)),
            text,
            ink: ink.into(),
            prose: None,
        }
    }
    pub(crate) fn facing(pair: Spread, text: SheetText, ink: Vec<Box<[LetterPaint]>>, start: usize) -> [Self; 2] {
        let pair = Arc::new(pair);
        let ink: Arc<[_]> = ink.into();
        [Side::Left, Side::Right].map(|side| Self {
            cache: Cache::new(if side == Side::Left { &pair.left } else { &pair.right }, start),
            surface: Surface::Facing(pair.clone(), side),
            text: text.clone(),
            ink: ink.clone(),
            prose: None,
        })
    }
    pub(crate) fn in_flow(mut self, create: impl FnOnce(Arc<Sheet>) -> StripPlacement) -> Self {
        let Surface::Page(local) = &self.surface else { unreachable!("a strip has a single grid") };
        let info = create(local.clone());
        self.surface = Surface::Strip(Arc::new(info), local.clone());
        self
    }
    pub(crate) fn translated(&self, by: crate::Point) -> Self {
        let Surface::Strip(prior, _) = &self.surface else { return self.clone() };
        self.on_sheet(prior.flow_bounds.translate(by), prior.offset + by)
    }
    pub(crate) fn on_sheet(&self, flow_bounds: crate::Rect, offset: crate::Point) -> Self {
        let Surface::Strip(prior, _) = &self.surface else { return self.clone() };
        let info = StripPlacement { offset, flow_bounds, ..prior.as_ref().clone() };
        let mut sheet = info.local.as_ref().clone();
        sheet.translate(offset);
        Self {
            cache: Cache::new(&sheet, self.cache.seed.unwrap_or_default()),
            surface: Surface::Strip(Arc::new(info), Arc::new(sheet)),
            ..self.clone()
        }
    }
    pub(crate) fn with_text(self, prose: Option<Arc<ComicText>>) -> Self {
        Self { prose, ..self }
    }
    /// The Markdown set in the text panels (`::panel{text}`) of this page.
    pub fn panel_text(&self) -> Option<&ComicText> {
        self.prose.as_deref()
    }
    /// Slot geometry and numbering for a strip. Dedicated pages and
    /// the two halves of a spread have no in-flow reservation.
    pub fn strip(&self) -> Option<&StripPlacement> {
        match &self.surface {
            Surface::Strip(info, _) => Some(info),
            _ => None,
        }
    }
    /// Physical grid, image placements, panel outlines and split handles.
    pub fn sheet(&self) -> &Sheet {
        match &self.surface {
            Surface::Page(page) | Surface::Strip(_, page) => page,
            Surface::Facing(pair, Side::Left) => &pair.left,
            Surface::Facing(pair, Side::Right) => &pair.right,
        }
    }
    /// Both physical projections, the binding geometry and the uncut
    /// frame. A single page has no facing sheet.
    pub fn spread(&self) -> Option<&Spread> {
        match &self.surface {
            Surface::Page(_) | Surface::Strip(..) => None,
            Surface::Facing(pair, _) => Some(pair),
        }
    }
    /// Logical text of the entire script, including both sides.
    pub fn text(&self) -> &SheetText {
        &self.text
    }

    /// Visible balloons and conflicts on this physical page.
    pub fn lettering(&self) -> LetteringView<'_> {
        match &self.surface {
            Surface::Page(sheet) => self.text.view(sheet),
            Surface::Strip(info, _) => self.text.view(&info.local).translated(info.offset),
            Surface::Facing(pair, side) => self.text.side(pair, *side),
        }
    }

    /// Positioned glyphs for a panel and its zero-based balloon ordinal
    /// on the uncut board. Use [Self::balloons] for physical visibility.
    pub fn ink(&self, panel: usize, balloon: usize) -> Option<&LetterPaint> {
        self.ink.get(panel)?.get(balloon)
    }

    /// Visit each visible balloon in logical order with its positioned
    /// glyphs. Apply [PlacedBalloon::offset] to the glyph coordinates to
    /// display them on this page. No shaping or path copies are involved.
    pub fn balloons(&self) -> impl Iterator<Item = (PlacedBalloon<'_>, &LetterPaint)> + '_ {
        self.lettering().balloons().map(move |b| (b, &self.ink[b.panel.index()][b.index]))
    }
}

/// One stop in the logical reading order of an illustrated sheet.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum ComicReading<'a> {
    /// One primary image with its optional foreground. The description
    /// belongs to the first leaf on which a crossing panel appears.
    Illustration(&'a crate::comics::PanelBox),
    /// A single visible dialogue, caption, note or effect in script order.
    Balloon(PlacedBalloon<'a>, &'a LetterPaint),
}

impl Comic {
    /// Visit artwork and lettering in logical panel order. This merges
    /// the two ordered projections without allocating a list. A panel
    /// crossing the spine has one description. Text stays on the page
    /// owning its centre, even when it extends beyond the artwork.
    pub fn reading_order(&self) -> impl Iterator<Item = ComicReading<'_>> + '_ {
        let sheet = self.sheet();
        let mut images = sheet
            .panels
            .iter()
            .filter(move |panel| (panel.art.is_some() || panel.overlay.is_some()) && !sheet.continues(panel))
            .peekable();
        let mut words = self.balloons().peekable();
        std::iter::from_fn(move || {
            if let Some((p, _)) = words.peek()
                && images.peek().is_none_or(|panel| p.panel.index() < panel.index)
            {
                return words.next().map(|(p, ink)| ComicReading::Balloon(p, ink));
            }
            images.next().map(ComicReading::Illustration)
        })
    }
}

impl Fragment {
    /// Physical comic composition owned by this fragment.
    pub fn comic(&self) -> Option<&Comic> {
        match self.object.as_deref()? {
            Object::Comic(value) => Some(value),
            _ => None,
        }
    }
}
impl Page {
    /// Dedicated comic sheet on this page. Ordinary template pages can
    /// use a comic design role without containing an authored page.
    pub fn comic(&self) -> Option<&Comic> {
        self.fragments.first()?.comic().filter(|c| c.strip().is_none())
    }
    /// Strips in physical fragment order, including floats. Each fragment
    /// exposes its source block, caption, column and page placement.
    pub fn strips(&self) -> impl Iterator<Item = (&Fragment, &Comic)> + '_ {
        self.fragments.iter().filter_map(|f| Some((f, f.comic().filter(|c| c.strip().is_some())?)))
    }
}

// Paint data belongs to a physical leaf. A solid border shares the clip
// allocation. Neither an unvisited page nor a hidden region reads pixels.
#[derive(Debug)]
struct Cache {
    seed: Option<usize>,
    commands: std::sync::OnceLock<usize>,
    panels: std::sync::OnceLock<crate::Result<Box<[PanelDrawing]>>>,
}
impl PartialEq for Cache {
    fn eq(&self, other: &Self) -> bool {
        self.seed == other.seed
    }
}
impl Cache {
    fn new(sheet: &Sheet, start: usize) -> Arc<Self> {
        let seeded =
            sheet.panels.iter().any(|p| p.border_style == crate::comics::BorderStyle::Rough && p.border_width > 0.);
        Arc::new(Self { seed: seeded.then_some(start), commands: Default::default(), panels: Default::default() })
    }
}
#[derive(Debug)]
pub(crate) struct PanelDrawing {
    pub paths: crate::comics::PanelPaths,
    pub art: Option<super::Image>,
    pub overlay: Option<super::Image>,
}

fn picture(art: &crate::comics::PlacedPicture, panel: &crate::comics::PanelBox, decorative: bool) -> super::Image {
    let p = &art.picture;
    let size = (p.width > 0. && p.height > 0.).then_some((p.width as u32, p.height as u32));
    let mut bounds = art.placement.bounds;
    if art.placement.mirrored {
        // The image group maps the local origin to the physical top right.
        bounds.x = 0.;
        bounds.y = 0.;
    }
    super::Image {
        id: p.id.clone(),
        file: Some(p.file.clone()),
        video: None,
        diagram: None,
        svg: None,
        bounds,
        alt: if decorative {
            Arc::default()
        } else {
            panel.authored_alt().cloned().unwrap_or_else(|| Arc::from(panel.alternative().as_ref()))
        },
        decorative,
        crop: None,
        intrinsic: size,
        slices: None,
        labels: None,
        tint: None,
    }
}
fn drawings(sheet: &Sheet, seed: usize) -> crate::Result<Vec<PanelDrawing>> {
    let panel = |p: &crate::comics::PanelBox| {
        let repeat = sheet.continues(p);
        Ok(PanelDrawing {
            paths: p.paths(seed)?,
            art: p.art.as_ref().map(|a| picture(a, p, repeat)),
            overlay: p.overlay.as_ref().map(|a| picture(a, p, repeat || p.art.is_some())),
        })
    };
    sheet.panels.iter().map(panel).collect()
}
impl Comic {
    /// The uncut comic for an output without pages, and the drawing of each
    /// of its panels.
    pub(crate) fn whole(&self) -> crate::Result<(std::borrow::Cow<'_, Sheet>, Vec<PanelDrawing>)> {
        use std::borrow::Cow;
        let sheet = self.spread().map_or(Cow::Borrowed(self.sheet()), |pair| Cow::Owned(pair.joined()));
        let drawings = drawings(&sheet, self.cache.seed.unwrap_or_default())?;
        Ok((sheet, drawings))
    }
    pub(crate) fn seeded(&self) -> bool {
        self.cache.seed.is_some()
    }
    pub(crate) fn relocated(&self, start: usize) -> Option<Self> {
        (self.cache.seed? != start).then(|| Self { cache: Cache::new(self.sheet(), start), ..self.clone() })
    }
    pub(crate) fn command_count(&self) -> &std::sync::OnceLock<usize> {
        &self.cache.commands
    }
    pub(crate) fn drawings(&self) -> crate::Result<&[PanelDrawing]> {
        self.cache
            .panels
            .get_or_init(|| Ok(drawings(self.sheet(), self.cache.seed.unwrap_or_default())?.into()))
            .as_deref()
            .map_err(Clone::clone)
    }
}
