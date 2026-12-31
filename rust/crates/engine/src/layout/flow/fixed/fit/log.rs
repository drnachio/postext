//! Compares the boxes of a sheet with those that its template draws.
use super::super::groups::{Boxes, Settled, Sizing};
use super::{BoxContent, Item, Prepared, design, emptied};
use crate::{
    Rect,
    composed::anchor,
    vdt::{ReflowChange, ReflowEvent},
};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// Smaller changes are not told, in millimetres.
const LEAST: f64 = 0.5;

/// The boxes that a template draws, before the content of the page moves
/// them.
#[derive(Clone, Default)]
pub(in crate::layout::flow::fixed) struct Drawn {
    /// In the order of the frames, as [Boxes::rects].
    pub rects: Vec<Rect>,
    /// Frames that the band at the spine moved, before and after, on the
    /// axes of the template.
    pub spine: BTreeMap<usize, [Rect; 2]>,
    /// The scale of the pictures of a frame, and the frame that asked for it.
    pub pictures: BTreeMap<usize, (f64, usize)>,
}

impl Sizing {
    /// Solve the sheet again with the heights that the template writes: the
    /// least height of a frame that follows its content, where it has one.
    pub fn draw(&mut self, input: &Prepared, em: f64, now: &Boxes) -> Drawn {
        if input.comic.is_some() {
            return Drawn { pictures: std::mem::take(&mut self.pictures), ..Drawn::default() };
        }
        let design = &input.plan.template;
        let axes = input.page.page_to_flow(input.page.trim());
        let mut heights = self.heights.clone();
        let mut turned = Vec::new();
        for (k, (height, f)) in heights.iter_mut().zip(design.frames()).enumerate() {
            if f["minHeight"].is_object() {
                *height = 0.;
                // A turned frame takes its measured height from this map
                // before looking at the ordinary heights.
                if let Some(h) = self.turned.remove(&k) {
                    turned.push((k, h));
                }
            }
        }
        std::mem::swap(&mut heights, &mut self.heights);
        let grown = std::mem::take(&mut self.grown);
        let given = std::mem::take(&mut self.redistribute);
        let mut frames: Vec<_> = now.rects.iter().map(|&r| axes.bounds(r)).collect();
        for (&k, &r) in &now.uncut {
            frames[k] = r;
        }
        self.settled = Some(Settled { frames, modules: now.modules.clone() });
        let spine = RefCell::default();
        let rects = design::boxes_with(&input.page, design, input.at, em, self, Some(&spine)).rects;
        self.settled = None;
        self.heights = heights;
        self.turned.extend(turned);
        self.grown = grown;
        self.redistribute = given;
        Drawn { rects, spine: spine.into_inner(), pictures: std::mem::take(&mut self.pictures) }
    }
}

/// To a tenth. A hair over the half goes up, so that lengths that differ in
/// noise alone read the same.
fn tenth(mm: f64) -> f64 {
    ((mm * 10. + if mm >= 0. { 1e-6 } else { -1e-6 }) + 0.5).floor() / 10. + 0.
}

struct Motion {
    frame: usize,
    from: Rect,
    to: Rect,
    /// What moves it, the nearest first.
    after: Vec<usize>,
}
impl Motion {
    /// Its changes of height, width, top and left.
    fn changes(&self) -> [f64; 4] {
        let (a, b) = (self.from, self.to);
        [b.height - a.height, b.width - a.width, b.y - a.y, b.x - a.x]
    }
}

/// The motions of a sheet, by frame.
struct Motions<'a> {
    all: BTreeMap<usize, Motion>,
    causes: BTreeMap<usize, Option<usize>>,
    mm: f64,
    input: &'a Prepared,
}
impl<'a> Motions<'a> {
    fn new(input: &'a Prepared, boxes: &Boxes) -> Self {
        let design = &input.plan.template;
        let axes = input.page.page_to_flow(input.page.trim());
        let groups = design.groups();
        let members = |g: &serde_json::Value| -> Vec<usize> {
            let names = g["frames"].as_array().into_iter().flatten();
            names.filter_map(|n| design.frame_index(n.as_str()?)).collect()
        };
        let mut owner = vec![None; design.frames().len()];
        for (g, group) in groups.iter().enumerate() {
            for k in members(group) {
                owner[k].get_or_insert(g);
            }
        }
        let expand = |item: &serde_json::Value| -> Vec<usize> {
            let Some(name) = anchor(item) else { return vec![] };
            if let Some(k) = design.frame_index(name) {
                return vec![k];
            }
            let mut frames = design.group(name).map(members).unwrap_or_default();
            frames.reverse();
            frames
        };
        let mut all = BTreeMap::new();
        for (k, f) in design.frames().iter().enumerate() {
            if boxes.skip(k) {
                continue;
            }
            let (from, to) = (axes.bounds(boxes.drawn.rects[k]), axes.bounds(boxes.rects[k]));
            if from == to {
                all.insert(k, Motion { frame: k, from, to, after: vec![] });
                continue;
            }
            let mut after = expand(f);
            if let Some(g) = owner[k] {
                let peers = members(&groups[g]);
                let at = peers.iter().position(|&i| i == k).unwrap_or_default();
                after.extend(peers[..at].iter().rev());
                after.extend(expand(&groups[g]));
                after.extend(&peers[at + 1..]);
            }
            all.insert(k, Motion { frame: k, from, to, after });
        }
        Self { all, causes: BTreeMap::new(), mm: input.page.dpi / 25.4, input }
    }

    fn told(&self, px: f64) -> bool {
        px.abs() / self.mm >= LEAST
    }

    /// The nearest frame it follows that grew, else that changed its size,
    /// else what set off the nearest that moved.
    fn cause(&mut self, k: usize) -> Option<usize> {
        let mut path = vec![];
        let mut at = k;
        let found = loop {
            if let Some(&known) = self.causes.get(&at) {
                break known.or_else(|| path.last().map(|_| at));
            }
            if path.contains(&at) {
                break Some(at);
            }
            path.push(at);
            let after = self.all.get(&at).map_or(&[][..], |m| &m.after);
            let which = |test: &dyn Fn([f64; 4]) -> bool| {
                after.iter().copied().find(|&i| i != at && self.all.get(&i).is_some_and(|m| test(m.changes())))
            };
            let grew = |c: [f64; 4]| c[0] / self.mm >= LEAST || c[1] / self.mm >= LEAST;
            let sized = |c: [f64; 4]| self.told(c[0]) || self.told(c[1]);
            let moved = |c: [f64; 4]| self.told(c[2]) || self.told(c[3]);
            if let Some(i) = which(&grew).or_else(|| which(&sized)) {
                break Some(i);
            }
            match which(&moved) {
                Some(i) => at = i,
                None => break (path.len() > 1).then_some(at),
            }
        };
        for i in path {
            self.causes.insert(i, found.filter(|&f| f != i));
        }
        found
    }

    fn name(&self, k: usize) -> Arc<str> {
        self.input.plan.template.frames()[k]["name"].as_str().unwrap_or_default().into()
    }

    /// Its size first and then its place, down the page before across it.
    fn tell(&mut self, k: usize, out: &mut Vec<ReflowEvent>) {
        let Some(m) = self.all.get(&k) else { return };
        let changes = m.changes();
        if !changes.iter().any(|&c| self.told(c)) {
            return;
        }
        debug_assert_eq!(m.frame, k);
        let starts = [m.from.height, m.from.width, m.from.y, m.from.x];
        let cause = self.cause(k).map(|i| self.name(i));
        for (n, (start, by)) in starts.into_iter().zip(changes).enumerate() {
            if !self.told(by) {
                continue;
            }
            // The change is rounded once: two frames that moved together
            // say the same.
            let from = tenth(start / self.mm);
            let to = tenth(from + tenth(by / self.mm));
            let across = n % 2 == 1;
            let change =
                if n < 2 { ReflowChange::Size { across, from, to } } else { ReflowChange::Move { across, from, to } };
            let own = n < 2 && by > 0.;
            out.push(ReflowEvent { frame: self.name(k), change, cause: cause.clone().filter(|_| !own) });
        }
    }
}

/// The changes on a sheet, frame by frame in the order of the template.
/// `boxes` has the drawing of the template beside the boxes of the page.
pub(super) fn events(
    input: &Prepared,
    boxes: &Boxes,
    stories: &[Vec<Item>],
    content: &[BoxContent],
) -> Vec<ReflowEvent> {
    let mut out = vec![];
    if boxes.drawn.rects.len() != boxes.rects.len() {
        return out;
    }
    let mut motions = Motions::new(input, boxes);
    let mm = motions.mm;
    let upright = !input.page.writing.vertical();
    for (&k, &[placed, kept]) in &boxes.drawn.spine {
        if boxes.skip(k) {
            continue;
        }
        let along = |r: Rect| if upright { [r.x, r.width] } else { [r.y, r.height] };
        let ([a, width], [b, left]) = (along(placed), along(kept));
        let near = |v: f64| (v / mm * 10. + 0.5).floor() / 10.;
        // A length of its own, whatever the direction of the lines.
        let change = if (left - width).abs() > 0.5 {
            ReflowChange::Size { across: false, from: near(width), to: near(left) }
        } else {
            ReflowChange::Move { across: false, from: near(a), to: near(b) }
        };
        out.push(ReflowEvent { frame: motions.name(k), change, cause: Some("gutter".into()) });
    }
    for (k, slot) in content.iter().enumerate() {
        if boxes.skip(k) {
            continue;
        }
        // One whose whole story goes to another page takes no room here.
        if !emptied(input, content, k) {
            motions.tell(k, &mut out);
        }
        let mut push = |change, cause| out.push(ReflowEvent { frame: motions.name(k), change, cause });
        let held = slot.columns.iter().any(|c| !c.pieces.is_empty());
        // Of a chain, only the frames that show a picture say that it is smaller.
        let pictures = slot.story.is_some_and(|s| {
            slot.columns.iter().flat_map(|c| &c.pieces).any(|p| super::pictured(&stories[s][p.item], p.lines.clone()))
        });
        if let Some(&(scale, by)) = boxes.drawn.pictures.get(&k).or(slot.linked_pictures.as_ref()).filter(|_| pictures)
        {
            push(ReflowChange::Pictures { scale }, (by != k).then(|| motions.name(by)));
        }
        let scale = slot.linked_scale.unwrap_or(input.formats[k].scale);
        if held && scale != 1. {
            push(ReflowChange::Text { scale }, None);
        }
        if slot.overflow > 0.5 {
            push(ReflowChange::Overflow { excess: (slot.overflow / mm * 10. + 0.5).floor() / 10. }, None);
        }
    }
    out
}
