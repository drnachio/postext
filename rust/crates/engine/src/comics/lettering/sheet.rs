//! Page-level comic lettering. The sheet geometry is a separate input,
//! so a change of script or font can reuse previously fitted pictures.
mod area;
mod item;
mod notes;
mod view;
pub use view::{LetteringView, PlacedBalloon};

use self::area::Background;
use super::{
    Catalogue,
    panel::{LetterItem, Lettered, Letterer, PanelPolicy},
    placement::PanelArea,
};
use crate::{
    CancellationToken, Error, Rect, Result, Typesetter,
    comics::{BorderStyle, FrameLayout, PanelBox, Placement, Role, Script, Sheet, Spread, SpreadLayout, Utterance},
};
pub use notes::{ArtNotes, Speaker};
use std::sync::Arc;

fn border(p: &PanelBox) -> f64 {
    if p.border_style == BorderStyle::None { 0. } else { p.border_width.max(0.) }
}

/// Immutable panel results in script reading order, independent of the
/// chapter's start. Cloning this value shares the geometry and all text.
/// A spread retains one result across both physical page projections.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetText {
    panels: Arc<[Lettered]>,
}
impl SheetText {
    /// Ordered panels with dialogue, captions, notes or sound effects.
    /// Empty and art-only panels have no entry.
    pub fn panels(&self) -> &[Lettered] {
        &self.panels
    }
    /// Look up the lettering by the panel's original index on the sheet.
    pub fn panel(&self, index: usize) -> Option<&Lettered> {
        let slot = self.panels.binary_search_by_key(&index, Lettered::index).ok()?;
        self.panels.get(slot)
    }
}

/// A script and the uncut page it belongs to. Configuration and art
/// geometry are borrowed. Compose after layout, before translating a
/// strip or cutting a spread into physical page views.
#[derive(Clone, Debug)]
pub struct SheetPlan<'a> {
    /// Parsed script with offsets relative to the opening fence.
    pub script: &'a Script,
    /// Fitted artwork, grid and bounds in page coordinates.
    pub sheet: &'a Sheet,
    /// Resolved project styles at the sheet's effective resolution.
    pub catalogue: &'a Catalogue,
    /// Trim box used to contain ordinary text.
    pub trim: Rect,
    /// Outermost limit for effects on panels in the bleed.
    pub bleed: Rect,
    /// Absolute keep-out areas, for example the gutter of a spread.
    pub avoid: &'a [Rect],
    /// Placement and shaping policy. The group base advances by 1000
    /// for each panel, including unlettered cells.
    pub policy: PanelPolicy,
}

impl<'a> SheetPlan<'a> {
    /// Letter a full page or strip in the same coordinate system used
    /// by [`FrameLayout::layout`].
    pub fn new(script: &'a Script, sheet: &'a Sheet, layout: &FrameLayout, catalogue: &'a Catalogue) -> Self {
        Self {
            script,
            sheet,
            catalogue,
            trim: layout.trim,
            bleed: layout.bleed,
            avoid: &[],
            policy: catalogue.policy().clone(),
        }
    }
    /// Letter both pages together while reserving the binding area.
    pub fn spread(script: &'a Script, spread: &'a Spread, layout: &SpreadLayout, catalogue: &'a Catalogue) -> Self {
        Self {
            avoid: std::slice::from_ref(&spread.avoid),
            ..Self::new(script, &spread.whole, layout.board(), catalogue)
        }
    }
    /// Compose using an in-memory annotation lookup. A project can
    /// supply `|id| ArtNotes::lookup(&document, id)`. No image bytes are
    /// needed for measurement or placement.
    pub fn compose(
        &self,
        worker: &mut Typesetter,
        cache: &mut Letterer,
        lookup: impl FnMut(&str) -> Result<ArtNotes>,
    ) -> Result<SheetText> {
        self.compose_with(worker, cache, lookup, &CancellationToken::new(), |_, _, _| {})
    }
    /// Cancellable version. The observer sees the exact effective inputs
    /// for each nonempty panel before the cache check. It can report
    /// progress or inspect the obstacles without a second layout pass.
    /// A failed or cancelled operation returns no partial sheet.
    pub fn compose_with(
        &self,
        worker: &mut Typesetter,
        cache: &mut Letterer,
        lookup: impl FnMut(&str) -> Result<ArtNotes>,
        cancel: &CancellationToken,
        observe: impl FnMut(&PanelArea, &[LetterItem], &PanelPolicy),
    ) -> Result<SheetText> {
        self.compose_resolving(worker, cache, lookup, cancel, |_| Ok(()), observe)
    }
    pub(crate) fn compose_resolving(
        &self,
        worker: &mut Typesetter,
        cache: &mut Letterer,
        mut lookup: impl FnMut(&str) -> Result<ArtNotes>,
        cancel: &CancellationToken,
        mut resolve: impl FnMut(&mut LetterItem) -> Result<()>,
        mut observe: impl FnMut(&PanelArea, &[LetterItem], &PanelPolicy),
    ) -> Result<SheetText> {
        cancel.check()?;
        if self.sheet.side.is_some()
            || self.sheet.dpi != self.catalogue.dpi()
            || self.script.length.utf16 != self.sheet.length
            || !self.trim.is_valid()
            || !self.bleed.is_valid()
            || !self.avoid.iter().all(|r| r.is_valid())
        {
            return Err(Error::Layout("inconsistent comic lettering frame".into()));
        }
        let mut background = Vec::with_capacity(self.sheet.panels.len());
        for (i, p) in self.sheet.panels.iter().enumerate() {
            cancel.check()?;
            if p.index != i || p.panel.is_some_and(|j| j >= self.script.panels.len()) {
                return Err(Error::Layout("inconsistent comic panel index".into()));
            }
            let inset = p.panel.is_some_and(|j| self.script.panels[j].properties.get("inset").is_some());
            let art = match &p.art {
                Some(art) if p.polygon.len() > 2 => {
                    notes::Projected::read(p, art, lookup(&art.picture.id)?, self.catalogue.em())?
                }
                _ => Default::default(),
            };
            background.push(Background { panel: p, inset, art });
        }
        let mut panels = Vec::new();
        let mut items = Vec::new();
        let mut policy = self.policy.clone();
        for (i, b) in background.iter().enumerate() {
            cancel.check()?;
            let Some(j) = b.panel.panel else { continue };
            let lines = &self.script.panels[j].items;
            if lines.is_empty() {
                continue;
            }
            if lines.len() > policy.limits.items {
                return Err(Error::Limit("lettering item count"));
            }
            let area = self.area(&background, i, lines.iter().any(leaves), &panels)?;
            items.clear();
            let mut budget = policy.limits.units;
            for (k, line) in lines.iter().enumerate() {
                cancel.check()?;
                let mut item = self.catalogue.item(b.panel, k, line)?;
                resolve(&mut item)?;
                budget = budget.checked_sub(item.text.sources().len()).ok_or(Error::Limit("panel text length"))?;
                items.push(item);
            }
            if b.panel.polygon.len() < 3 {
                panels.push(Lettered::without_room(i, &items));
                continue;
            }
            policy.group_base = i
                .checked_mul(1000)
                .and_then(|n| self.policy.group_base.checked_add(n))
                .ok_or(Error::Limit("comic group base"))?;
            observe(&area, &items, &policy);
            panels.push(cache.compose_with(worker, &area, &items, &policy, cancel)?);
        }
        cancel.check()?;
        Ok(SheetText { panels: panels.into() })
    }
}

fn leaves(line: &Utterance) -> bool {
    line.role == Role::Sound
        || line.properties.flag("break") == Some(true)
        || matches!(line.placement(), Some(Placement::At(_)))
}
