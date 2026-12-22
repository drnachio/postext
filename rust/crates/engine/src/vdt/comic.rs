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
    Facing(Arc<Spread>, Side),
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
}

impl Comic {
    pub(crate) fn single(sheet: Sheet, text: SheetText, ink: Vec<Box<[LetterPaint]>>, start: usize) -> Self {
        Self { cache: Cache::new(&sheet, start), surface: Surface::Page(Arc::new(sheet)), text, ink: ink.into() }
    }
    pub(crate) fn facing(pair: Spread, text: SheetText, ink: Vec<Box<[LetterPaint]>>, start: usize) -> [Self; 2] {
        let pair = Arc::new(pair);
        let ink: Arc<[_]> = ink.into();
        [Side::Left, Side::Right].map(|side| Self {
            cache: Cache::new(if side == Side::Left { &pair.left } else { &pair.right }, start),
            surface: Surface::Facing(pair.clone(), side),
            text: text.clone(),
            ink: ink.clone(),
        })
    }
    /// Physical grid, image placements, panel outlines and split handles.
    pub fn sheet(&self) -> &Sheet {
        match &self.surface {
            Surface::Page(page) => page,
            Surface::Facing(pair, Side::Left) => &pair.left,
            Surface::Facing(pair, Side::Right) => &pair.right,
        }
    }
    /// Both physical projections, the binding geometry and the uncut
    /// frame. A single page has no facing sheet.
    pub fn spread(&self) -> Option<&Spread> {
        match &self.surface {
            Surface::Page(_) => None,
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
        self.fragments.first()?.comic()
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
    }
}
impl Comic {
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
            .get_or_init(|| {
                self.sheet()
                    .panels
                    .iter()
                    .map(|p| {
                        let repeat = self.sheet().continues(p);
                        Ok(PanelDrawing {
                            paths: p.paths(self.cache.seed.unwrap_or_default())?,
                            art: p.art.as_ref().map(|a| picture(a, p, repeat)),
                            overlay: p.overlay.as_ref().map(|a| picture(a, p, repeat || p.art.is_some())),
                        })
                    })
                    .collect()
            })
            .as_deref()
            .map_err(Clone::clone)
    }
}
