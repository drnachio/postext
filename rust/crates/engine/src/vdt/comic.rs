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
    text: SheetText,
    // The original panel number indexes this table, even on a half
    // where earlier panels have been clipped away entirely.
    ink: Arc<[Box<[LetterPaint]>]>,
}

impl Comic {
    pub(crate) fn single(sheet: Sheet, text: SheetText, ink: Vec<Box<[LetterPaint]>>) -> Self {
        Self { surface: Surface::Page(Arc::new(sheet)), text, ink: ink.into() }
    }
    pub(crate) fn facing(pair: Spread, text: SheetText, ink: Vec<Box<[LetterPaint]>>) -> [Self; 2] {
        let pair = Arc::new(pair);
        let ink: Arc<[_]> = ink.into();
        [Side::Left, Side::Right].map(|side| Self {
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
