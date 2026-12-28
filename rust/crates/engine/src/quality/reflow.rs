//! What each composed page changed so that its content fits.
use super::wording;
use crate::{
    Page, Snapshot,
    quality::{FrameEdge, Overlap, OverlapNotice},
    vdt::{ComposedModule, ComposedPage, ReflowChange, ReflowEvent},
};
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// The changes to the frames of one page, in the order of the template.
#[derive(Clone, Debug, PartialEq)]
pub struct PageReflow {
    /// Zero-based page.
    pub page: usize,
    /// Its printed number.
    pub label: Arc<str>,
    /// Template of the page.
    pub template: Arc<str>,
    /// Zero-based ordinal of the page fence within its chapter.
    pub fence: usize,
    /// Zero-based chapter of the fence.
    pub chapter: usize,
    /// What changed.
    pub events: Vec<ReflowEvent>,
    /// The same in English, one line for each event.
    pub lines: Vec<String>,
}

impl ReflowEvent {
    /// The event with the names and the fields of 1.x.
    pub fn exchange(&self) -> Value {
        let mut out = Map::new();
        let mut set = |key: &str, value: Value| _ = out.insert(key.into(), value);
        set("frame", self.frame.as_ref().into());
        set("kind", self.code().into());
        match &self.change {
            &(ReflowChange::Size { across, from, to } | ReflowChange::Move { across, from, to }) => {
                set("fromMm", from.into());
                set("toMm", to.into());
                if across {
                    set("axis", "x".into());
                }
            }
            &(ReflowChange::Pictures { scale } | ReflowChange::Text { scale }) => set("scale", scale.into()),
            &ReflowChange::Overflow { excess } => set("toMm", excess.into()),
            ReflowChange::Continued { page, to, chapter } => {
                if let Some(chapter) = chapter {
                    set("toChapter", (*chapter).into());
                }
                set("toPage", (*page).into());
                set("toFrame", to.as_ref().into());
            }
            &ReflowChange::Covered { area } => set("areaMm2", area.into()),
            ReflowChange::Outside { excess, past } => {
                set("toMm", (*excess).into());
                let past = match past {
                    FrameEdge::Trim => "trim".to_owned(),
                    FrameEdge::Bleed => "bleed".to_owned(),
                    FrameEdge::Frame(name) | FrameEdge::Group(name) => format!("#{name}"),
                };
                set("past", past.into());
            }
            ReflowChange::Unconnected => (),
        }
        if let Some(cause) = &self.cause {
            set("cause", cause.as_ref().into());
        }
        out.into()
    }
}

impl PageReflow {
    /// The record with the names and the fields of 1.x.
    pub fn exchange(&self) -> Value {
        json!({
            "pageIndex": self.page,
            "pageLabel": self.label.as_ref(),
            "template": self.template.as_ref(),
            "fenceIndex": self.fence,
            "events": self.events.iter().map(ReflowEvent::exchange).collect::<Vec<_>>(),
            "lines": self.lines,
        })
    }
}

/// Puts an event after the others of its frame, or where the template has it.
fn insert(list: &mut Vec<ReflowEvent>, sheet: &ComposedPage, event: ReflowEvent) {
    let place = |name: &str| sheet.laid.template.frame_index(name).unwrap_or(0);
    let own = place(&event.frame);
    let at = list.iter().rposition(|e| e.cause.as_deref() != Some("gutter") && place(&e.frame) <= own);
    list.insert(at.map_or(0, |i| i + 1), event);
}

impl Snapshot {
    /// What the composed pages changed of the drawing of their templates so
    /// that their content fits: frames that grew, moved, were made smaller,
    /// went on to another page or still do not fit. Pages without a change
    /// are left out. No layout work is performed.
    pub fn reflow(&self) -> Vec<PageReflow> {
        let mut overlaps = vec![];
        let of = |page: &Page| {
            let sheet = page.composed.as_deref()?;
            if sheet.half != Some(1) {
                overlaps = self.frame_overlaps(page);
            }
            self.changes(page, sheet, &overlaps)
        };
        self.pages().filter_map(of).collect()
    }

    /// The part of [Self::reflow] that a page has.
    pub fn page_reflow(&self, index: usize) -> Option<PageReflow> {
        let page = self.page(index)?;
        let sheet = page.composed.as_deref()?;
        let first = if sheet.half == Some(1) { self.page(index.checked_sub(1)?)? } else { page };
        self.changes(page, sheet, &self.frame_overlaps(first))
    }

    fn changes(&self, page: &Page, sheet: &ComposedPage, overlaps: &[OverlapNotice]) -> Option<PageReflow> {
        let mut events = sheet.log.to_vec();
        for n in overlaps.iter().filter(|n| n.page == page.index) {
            let Some(frame) = n.frame.clone() else { continue };
            let (change, cause) = match &n.overlap {
                Overlap::Covered { by, area, .. } => (ReflowChange::Covered { area: *area }, Some(by.clone())),
                Overlap::Outside { past, excess, .. } => {
                    (ReflowChange::Outside { excess: *excess, past: past.clone() }, None)
                }
                _ => continue,
            };
            insert(&mut events, sheet, ReflowEvent { frame, change, cause });
        }
        // The two pages of a spread are one sheet.
        let other = match sheet.half {
            Some(0) => page.index + 1,
            Some(_) => page.index.wrapping_sub(1),
            None => page.index,
        };
        for frame in sheet.frames.iter().filter(|f| f.facing.is_none()) {
            let Some((to, next)) = self.frame_successor(page.index, &frame.name) else { continue };
            if to.index == page.index || to.index == other {
                continue;
            }
            let chapter = frame.continues_to_chapter;
            let change = ReflowChange::Continued { page: to.index, to: next.id.clone(), chapter };
            let event = ReflowEvent { frame: frame.name.clone(), change, cause: None };
            let at = events.iter().rposition(|e| e.frame == event.frame).map_or(events.len(), |i| i + 1);
            events.insert(at, event);
        }
        // Modules that went on whole left nothing here to point from.
        // The rest of a story can stand on pages before theirs.
        let added = self.window(page.index + 1..self.page_count()).map_while(|next| match next.composed.as_deref() {
            Some(on) => (on.first == sheet.first).then_some(Some((next, on))),
            // A blank page before a spread.
            None => next.blank_reason.is_some().then_some(None),
        });
        let next =
            added.flatten().filter(|(_, on)| on.half == sheet.half).find(|(_, on)| !on.placed_modules().is_empty());
        if let Some((next, on)) = next.filter(|_| sheet.pending_module_count() > 0) {
            let moved = |name: &str| {
                let of = |m: &ComposedModule| name.strip_prefix(m.name.as_ref()).is_some_and(|s| s.starts_with('.'));
                on.placed_modules().iter().any(of)
            };
            for frame in on.frames.iter().filter(|f| f.fence.is_some() && f.facing.is_none() && moved(&f.name)) {
                let change = ReflowChange::Continued { page: next.index, to: frame.id.clone(), chapter: None };
                events.push(ReflowEvent { frame: frame.name.clone(), change, cause: None });
            }
        }
        // The ends that connectors leave out come last.
        events.sort_by_key(|e| matches!(e.change, ReflowChange::Unconnected));
        if events.is_empty() {
            return None;
        }
        let label = |index: usize| self.page(index).map(|p| p.label.to_string());
        let lines = events.iter().map(|e| wording::reflow(e, label)).collect();
        Some(PageReflow {
            page: page.index,
            label: page.label.clone(),
            template: sheet.template.clone(),
            fence: sheet.index,
            chapter: sheet.first.chapter,
            events,
            lines,
        })
    }
}
