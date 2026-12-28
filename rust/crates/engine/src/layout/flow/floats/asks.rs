//! The place an author asks for a float: a page, a column and an edge
//! (`placement.pin`), or the head of the page that names it
//! (`placement.citingPage`).
use super::{Floats, Item, Pagination, Pending, Slice};
use crate::{
    Diagnostic, Resource,
    layout::{Content, FloatPosition, Plan},
    project::Placement,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Pages after the citation that a pin can name.
pub(in crate::layout) const FARTHEST: u32 = 3;
/// Placements in which a float can be proposed for the head of its page.
pub(in crate::layout) const ROUNDS: usize = 3;

/// The edge a float is offered first, that many pages after its citation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::layout) struct Pin {
    pub page: u32,
    pub column: Option<usize>,
    pub top: bool,
}

impl Pin {
    pub fn read(value: &Value) -> Option<Self> {
        let whole = |v: &Value| v.as_f64().filter(|n| *n >= 0. && n.fract() == 0.);
        let page = whole(&value["page"]).filter(|n| *n <= f64::from(FARTHEST))?;
        let column = match &value["column"] {
            Value::Null => None,
            v => Some(whole(v)? as usize),
        };
        let top = match value["slot"].as_str()? {
            "top" => true,
            "bottom" => false,
            _ => return None,
        };
        Some(Self { page: page as u32, column, top })
    }
}

/// What the author asks of one float, and whether it can be had.
#[derive(Clone, Copy, Default)]
pub(super) struct Ask {
    pub pin: Option<Pin>,
    /// It may head the page or the column that names it.
    pub heads: bool,
}

impl Ask {
    pub fn read(plan: &Plan<'_>, item: &Item) -> Self {
        let Some(resource) = item.anchor.as_ref().and_then(|key| plan.doc.resource(key)) else {
            return Self::default();
        };
        let place: Placement<'_> = resource.placement_in(plan.doc);
        let upright = plan.styles.page.writing.vertical();
        if place.get("span") == "side" || !upright && (place.clockwise().is_some() || place.plate_area().is_some()) {
            return Self::default();
        }
        let ask = place.get("citingPage");
        let ask = if ask.is_null() { &plan.styles.settings["layout"]["floatsAtCitingPage"] } else { ask };
        Self {
            // Only the figure itself can be pinned, not all those of a type.
            pin: Pin::read(&resource.metadata()["placement"]["pin"]),
            heads: *ask == true && item.floats().is_some_and(|(p, _)| p != FloatPosition::Bottom),
        }
    }
}

impl Ask {
    /// Whether some float of the book may head its page.
    fn any_heads(plan: &Plan<'_>) -> bool {
        let given = |r: &Resource| *r.placement_in(plan.doc).get("citingPage") == true;
        plan.styles.settings["layout"]["floatsAtCitingPage"] == true || plan.doc.resources().iter().any(given)
    }
}

/// Floats that head the page that names them, by their place in the queue.
/// They are found on a finished placement and set in the next one.
#[derive(Default)]
pub(in crate::layout) struct Heads {
    pub set: BTreeMap<usize, (u32, usize)>,
    /// Their citation left the page, or they found no room there.
    refused: BTreeSet<usize>,
}

struct Cited {
    page: u32,
    column: usize,
}

/// The slices of the text of a placement, by their item.
struct Reading<'a> {
    flow: &'a Pagination,
    text: Vec<&'a Slice>,
}

impl<'a> Reading<'a> {
    fn new(flow: &'a Pagination, regular: usize) -> Self {
        let text = flow.slices.iter().filter(|s| !s.floating && s.item < regular).collect::<Vec<_>>();
        debug_assert!(text.is_sorted_by_key(|s| s.item) && flow.slices.is_sorted_by_key(|s| s.page));
        Self { flow, text }
    }

    fn from(&self, item: usize) -> &[&'a Slice] {
        &self.text[self.text.partition_point(|s| s.item < item)..]
    }
}

/// The slices of a page, in a placement that has them page by page.
fn on_page(slices: &[Slice], page: usize) -> &[Slice] {
    let start = slices.partition_point(|s| s.page < page);
    &slices[start..start + slices[start..].partition_point(|s| s.page == page)]
}

impl Floats {
    /// The entry of the queue that sets an object.
    pub(super) fn entry(&self, item: usize) -> Option<&Pending> {
        let at = *self.entries.get(item.checked_sub(self.regular)?)?;
        self.queue.get(at as usize)
    }

    /// Drop the heads that `flow` could not keep.
    pub(in crate::layout::flow) fn drop_heads(&mut self, items: &[Item], flow: &Pagination) -> bool {
        let lost = self.lost_heads(items, flow);
        for (at, _) in &lost {
            self.heads.set.remove(at);
            self.heads.refused.insert(*at);
        }
        !lost.is_empty()
    }

    /// The heads that `flow` does not hold, with the page of each.
    pub(in crate::layout::flow) fn lost_heads(&self, items: &[Item], flow: &Pagination) -> Vec<(usize, usize)> {
        if self.heads.set.is_empty() {
            return vec![];
        }
        let text = Reading::new(flow, self.regular);
        let holds = |at: usize, (page, column): (u32, usize)| {
            let (n, whole) = self.across(&items[self.queue[at].item], flow);
            let from = column.min(self.columns.saturating_sub(n));
            flow.space.headed.contains(&self.queue[at].item)
                && self
                    .cited(items, &text, at)
                    .is_some_and(|c| c.page == page && (whole || (from..from + n).contains(&c.column)))
        };
        let asked = self.heads.set.iter().filter(|(at, slot)| !holds(**at, **slot));
        asked.map(|(at, slot)| (*at, slot.0 as usize)).collect()
    }

    fn across(&self, item: &Item, _: &Pagination) -> (usize, bool) {
        let n = item.floats().map_or(1, |(_, n)| n).min(self.columns);
        let whole = (item.style.span || n > 1 && n == self.columns) && self.banded;
        (if whole { self.columns } else { n }, whole)
    }

    /// The line that names a float. Declared in the text, it is the first
    /// one after it.
    fn line<'a>(&self, items: &[Item], text: &Reading<'a>, entry: &Pending) -> Option<&'a Slice> {
        if entry.cited() {
            let line = match (&items[entry.anchor].content, entry.source) {
                (Content::Text { paragraph, .. }, Some(at)) => {
                    paragraph.lines.iter().rposition(|l| l.source.start <= at).unwrap_or(0)
                }
                _ => 0,
            };
            let own = text.from(entry.anchor).iter().take_while(|s| s.item == entry.anchor);
            own.filter(|s| s.lines.start <= line).last().copied()
        } else {
            let first = entry.anchor + usize::from(!entry.before);
            text.from(first).iter().find(|s| items[s.item].lines() > 0).copied()
        }
    }

    /// The column of that line, in the first band of its page.
    fn cited(&self, items: &[Item], text: &Reading<'_>, at: usize) -> Option<Cited> {
        let slice = self.line(items, text, &self.queue[at])?;
        let above = |s: &Slice| s.wide && !s.floating && s.y <= slice.y;
        if on_page(&text.flow.slices, slice.page).iter().any(above) {
            return None;
        }
        Some(Cited { page: slice.page as u32, column: slice.column })
    }

    /// The figures that a line of the text names, with the page and the
    /// item of that line.
    pub(in crate::layout::flow) fn citations(&self, items: &[Item], flow: &Pagination) -> Vec<(usize, usize, usize)> {
        let figure =
            |e: &&Pending| e.cited() && e.ask.pin.is_none() && matches!(items[e.item].content, Content::Display(_));
        if self.queue.is_empty() {
            return vec![];
        }
        let text = Reading::new(flow, self.regular);
        let line = |e: &Pending| Some((e.item, self.line(items, &text, e)?.page, e.anchor));
        self.queue.iter().filter(figure).filter_map(line).collect()
    }

    /// Whether a chapter follows a page without text, whose break counts as
    /// none, so that its own first page can have heads.
    fn bare(&self, items: &[Item], flow: &Pagination, own: usize) -> bool {
        let mut before = own;
        flow.slices.iter().filter(|s| !s.floating).any(|s| {
            let chapter = items[s.item].id.chapter;
            let starts = chapter > before;
            before = before.max(chapter);
            starts && !flow.space.opened.contains(&(s.page as u32))
        })
    }

    /// The floats of `flow` that went past the page or the column that names
    /// them, and would fit at its head.
    pub(in crate::layout::flow) fn propose_heads(
        &mut self,
        plan: &Plan<'_>,
        items: &[Item],
        flow: &Pagination,
        shared: &mut bool,
    ) -> bool {
        // One left without a place may hold those of the chapters after it.
        let several = plan.chapters.len() > 1;
        let own = plan.only.map_or(0, |only| only.chapter);
        if several && !*shared && Ask::any_heads(plan) {
            let set: BTreeSet<_> = flow.slices.iter().filter(|s| s.floating).map(|s| s.item).collect();
            *shared = self.queue.iter().any(|e| items[e.item].id.chapter >= own && !set.contains(&e.item))
                || self.bare(items, flow, own);
        }
        if !self.queue.iter().any(|e| e.ask.heads) {
            return false;
        }
        let text = Reading::new(flow, self.regular);
        let mut landed: BTreeMap<usize, (u32, usize, usize)> = BTreeMap::new();
        for s in flow.slices.iter().filter(|s| s.floating) {
            landed.entry(s.item).or_insert((s.page as u32, s.column, 0)).2 += 1;
        }
        let before = self.heads.set.len();
        // The last page that takes a float of each kind so far. One without
        // a place comes after every page.
        let mut last: BTreeMap<Option<&str>, u32> = BTreeMap::new();
        for (at, entry) in self.queue.iter().enumerate() {
            // The chapters before one set alone have none of theirs here.
            if items[entry.item].id.chapter < own {
                continue;
            }
            let place = landed.get(&entry.item).map_or(u32::MAX, |l| l.0);
            let sooner = last.get(&entry.kind.as_deref()).copied();
            last.insert(entry.kind.as_deref(), sooner.map_or(place, |page| page.max(place)));
            if !entry.ask.heads
                || entry.ask.pin.is_some()
                || self.heads.set.contains_key(&at)
                || self.heads.refused.contains(&at)
            {
                continue;
            }
            let item = &items[entry.item];
            let (Some(&(page, column, 1)), Some(cited)) = (landed.get(&entry.item), self.cited(items, &text, at))
            else {
                continue;
            };
            let (_, whole) = self.across(item, flow);
            let later = page > cited.page || !whole && page == cited.page && column > cited.column;
            if later
                && !flow.space.opened.contains(&cited.page)
                && sooner.is_none_or(|page| page <= cited.page)
                && item.height() + self.grid <= self.share * self.height + 0.01
            {
                self.heads.set.insert(at, (cited.page, cited.column));
            }
        }
        self.heads.set.len() > before
    }

    /// The pins whose figure stands elsewhere.
    pub(in crate::layout::flow) fn missed_pins(
        &self,
        plan: &Plan<'_>,
        items: &[Item],
        flow: &Pagination,
    ) -> Vec<Diagnostic> {
        let asked = |r: &Resource| !r.metadata()["placement"]["pin"].is_null();
        if !plan.doc.resources().iter().any(asked) {
            return vec![];
        }
        let mut out = vec![];
        let mut told = BTreeSet::new();
        let text = Reading::new(flow, self.regular);
        // The place among the floats counts before one in the text.
        let slices = flow.slices.iter().filter(|s| s.floating).chain(flow.slices.iter().filter(|s| !s.floating));
        for s in slices {
            let item = &items[s.item];
            let Some(resource) = item.anchor.as_ref().and_then(|key| plan.doc.resource(key)) else { continue };
            if !matches!(item.content, Content::Display(_)) || !asked(resource) || !told.insert(resource.id()) {
                continue;
            }
            if let Some((reason, page)) = self.missed(items, &text, s, &resource.metadata()["placement"]["pin"]) {
                let mut d = Diagnostic::warning("floatPinMissed", "a figure is not where its pin asks");
                d.page = Some(s.page);
                d.source = super::super::authored(plan, item);
                d = d.with("resourceId", resource.id()).with("reason", reason);
                out.push(match page {
                    Some(page) => d.with("requestedPage", page),
                    None => d,
                });
            }
        }
        out
    }

    fn missed(
        &self,
        items: &[Item],
        text: &Reading<'_>,
        s: &Slice,
        raw: &Value,
    ) -> Option<(&'static str, Option<usize>)> {
        if Pin::read(raw).is_none() {
            let far = raw["page"].as_f64().is_some_and(|n| n.fract() == 0. && n > f64::from(FARTHEST));
            return Some((if far { "tooFar" } else { "unsupported" }, None));
        }
        let entry = self.entry(s.item).filter(|_| s.floating);
        let Some((entry, pin)) = entry.and_then(|e| Some((e, e.ask.pin?))) else {
            return Some(("unsupported", None));
        };
        let flow = text.flow;
        let page = self.line(items, text, entry)?.page + pin.page as usize;
        let at = flow.space.landings.get(&s.item)?;
        let own = on_page(&flow.slices, page);
        let bands = 1 + own.iter().filter(|s| flow.opens(s)).count();
        let exists = !own.is_empty();
        let absent = !at.whole && exists && pin.column.is_some_and(|c| c >= bands * self.columns);
        let column = at.whole || absent || pin.column.is_none_or(|c| c == at.band * self.columns + at.column);
        if at.page as usize != page || at.top != pin.top || !column {
            return Some(("notTaken", Some(page)));
        }
        absent.then_some(("column", Some(page)))
    }
}
