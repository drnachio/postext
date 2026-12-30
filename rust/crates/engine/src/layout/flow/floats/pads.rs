//! White that sets the figures at one edge of the columns level with each
//! other (`layout.alignFloatsAcrossColumns`).
use super::Floats;
use crate::{
    layout::{Content, Display, Item, flow::Pagination, flow::Slice, objects::Frame},
    vdt::Object,
};
use std::{collections::BTreeMap, sync::Arc};

/// Placements in which the white can change.
pub(in crate::layout) const ROUNDS: usize = 2;

/// White of a figure on one page: over its picture, and under its words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::layout) struct Pad {
    page: u32,
    above: f64,
    below: f64,
}

pub(in crate::layout) type Pads = BTreeMap<usize, Pad>;

/// Where an object was set, apart from its depth.
#[derive(Clone, Copy)]
pub(super) struct Landing {
    pub page: u32,
    /// The page of the text that asked for it.
    pub asked: u32,
    pub column: usize,
    pub band: usize,
    pub top: bool,
    /// It covers the page.
    pub whole: bool,
    /// An upright figure in one column, with its words above or under it.
    pub alone: bool,
}

/// An upright picture or table on its own.
pub(super) fn figure(item: &Item) -> Option<(&Display, crate::Rect)> {
    let Content::Display(d) = &item.content else { return None };
    if matches!(d.frame, Some(Frame::Turn { .. } | Frame::Upright { .. } | Frame::Plate(_))) {
        return None;
    }
    match d.object.as_deref()? {
        Object::Image(img) => Some((d, img.bounds)),
        Object::Table(table) => Some((d, table.bounds)),
        _ => None,
    }
}

impl Pad {
    /// The figure with its white, on the page that has it.
    pub fn set(self, item: &Item, page: Option<u32>) -> Option<Item> {
        let Content::Display(d) = &item.content else { return None };
        if page != Some(self.page) || d.adjust.whole.is_some() {
            return None;
        }
        let mut next = d.clone();
        next.shift(self.above);
        next.depth += self.below;
        next.adjust.below = self.below;
        next.adjust.whole = Some(Arc::new(d.clone()));
        Some(Item { content: Content::Display(next), ..item.clone() })
    }
}

struct Row {
    item: usize,
    column: usize,
    offset: f64,
}

/// A figure at the head of a column that reaches beside those at the foot.
struct Tall {
    item: usize,
    column: usize,
    words: f64,
    end: f64,
}

impl Floats {
    /// The white that the figures of `flow`, set with that of `now`, need.
    pub(in crate::layout::flow) fn level(&self, items: &[Item], flow: &Pagination, now: &Pads) -> Pads {
        let mut bands: BTreeMap<(u32, usize), Vec<(&Slice, Landing)>> = BTreeMap::new();
        for s in flow.slices.iter().filter(|s| s.floating && s.lines.start == 0) {
            if let Some(at) = flow.space.landings.get(&s.item).filter(|l| l.alone && l.page == s.page as u32)
                && self.entry(s.item).is_none_or(|e| e.ask.pin.is_none())
            {
                bands.entry((at.page, at.band)).or_default().push((s, *at));
            }
        }
        let mut out = Pads::new();
        for ((page, _), figures) in bands {
            self.level_band(items, page, &figures, now, &mut out);
        }
        out
    }

    fn level_band(&self, items: &[Item], page: u32, figures: &[(&Slice, Landing)], now: &Pads, out: &mut Pads) {
        let mut add = |item: usize, px: f64, above: bool| {
            if px >= 0.5 {
                let pad = out.entry(item).or_insert(Pad { page, ..Pad::default() });
                let side = if above { &mut pad.above } else { &mut pad.below };
                *side = side.max(px);
            }
        };
        let (mut heads, mut feet, mut lowest) = (vec![], vec![], BTreeMap::<usize, Tall>::new());
        // Where the words of a figure at the foot start without its white.
        let mut words = BTreeMap::new();
        for (s, at) in figures {
            let Some((d, body)) = figure(&items[s.item]) else { continue };
            let pad = now.get(&s.item).copied().filter(|p| p.page == page).unwrap_or_default();
            let picture = body.bottom() - pad.above;
            let under = d.depth - pad.below - body.bottom();
            if at.top {
                heads.push(Row { item: s.item, column: at.column, offset: picture });
                let end = s.y + d.depth - pad.above - pad.below;
                if lowest.get(&at.column).is_none_or(|t| end > t.end) {
                    lowest.insert(at.column, Tall { item: s.item, column: at.column, words: s.y + picture, end });
                }
            } else {
                feet.push(Row { item: s.item, column: at.column, offset: under });
                words.insert(s.item, s.y + d.depth - under);
            }
        }
        // A picture that fills its column has its words level with those at
        // the foot of the others, which rise to it.
        let highest = words.values().copied().fold(f64::INFINITY, f64::min);
        let tall: Vec<Tall> = lowest
            .into_values()
            .filter(|t| {
                !feet.is_empty()
                    && feet.iter().all(|r| r.column != t.column)
                    && self.height - t.end <= self.grid * 2.
                    && t.end > highest
            })
            .collect();
        if !tall.is_empty() {
            let target = tall.iter().map(|t| t.words).fold(f64::NEG_INFINITY, f64::max);
            if highest >= target - 0.5 {
                feet.iter().for_each(|r| add(r.item, words[&r.item] - target, false));
                for t in &tall {
                    if t.end + target - t.words <= self.height + 0.5 {
                        add(t.item, target - t.words, true);
                    }
                }
                heads.retain(|r| tall.iter().all(|t| t.item != r.item));
                feet.clear();
            }
        }
        for (rows, above) in [(heads, true), (feet, false)] {
            if rows.iter().all(|r| r.column == rows[0].column) {
                continue;
            }
            let target = rows.iter().map(|r| r.offset).fold(f64::NEG_INFINITY, f64::max);
            rows.iter().for_each(|r| add(r.item, target - r.offset, above));
        }
    }
}

/// Every figure has the same white in both.
pub(in crate::layout) fn same(a: &Pads, b: &Pads) -> bool {
    a.len() == b.len()
        && a.iter().all(|(item, p)| {
            b.get(item)
                .is_some_and(|q| p.page == q.page && (p.above - q.above).abs() < 0.5 && (p.below - q.below).abs() < 0.5)
        })
}
