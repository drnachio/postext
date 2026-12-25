//! Frames that cover each other or run past what holds them, and the
//! decoration of a template over the words of its frames.
mod decoration;
mod ink;
mod model;
mod moves;
pub use model::{FrameEdge, Overlap, OverlapChange, OverlapNotice};

use self::{
    ink::{Ink, Kind},
    moves::Limits,
};
use crate::{
    CancellationToken, Page, Rect, Result, Snapshot,
    composed::{anchor, pins},
    style::pixels,
    vdt::{ComposedFrame, ComposedPage, Laid},
};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

/// Thinner overlaps are a touch: two frames set edge to edge meet.
const DEPTH: f64 = 0.3;
/// Least area, in square millimetres.
const AREA: f64 = 1.;
/// Least length past a limit.
const EXCESS: f64 = 0.3;

fn tenth(v: f64) -> f64 {
    // A small negative length is no length.
    (v * 10.).round() / 10. + 0.
}

/// The first words of a finding.
fn excerpt<'a>(words: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut out = String::new();
    for word in words.flat_map(str::split_whitespace) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() >= 160 {
            break;
        }
    }
    (!out.is_empty()).then(|| out.chars().take(40).collect::<String>().trim_end().to_owned())
}

fn allows(design: &Value) -> bool {
    design["overlap"] == "allow"
}

struct Piece<'a> {
    page: &'a Page,
    frame: &'a ComposedFrame,
    /// Its settings in the template.
    design: &'a Value,
    /// Place in the template, for the frames of one layer.
    order: usize,
    ink: Vec<Ink>,
}
impl Piece<'_> {
    fn under(&self, other: &Self) -> bool {
        self.frame.layer.total_cmp(&other.frame.layer).then(self.order.cmp(&other.order)).is_lt()
    }
}

/// The frames of one page or of the two halves of a spread, in the axes of
/// their template.
struct Sheet<'a> {
    view: &'a Snapshot,
    info: &'a ComposedPage,
    laid: &'a Laid,
    pieces: Vec<Piece<'a>>,
    /// Pixels in a millimetre.
    mm: f64,
}

/// The frame or the group that holds a frame.
struct Host {
    edge: FrameEdge,
    rect: Rect,
}

impl<'a> Sheet<'a> {
    fn new(view: &'a Snapshot, info: &'a ComposedPage, halves: &[&'a Page]) -> Self {
        let laid = &*info.laid;
        let mut pieces = vec![];
        for page in halves {
            let Some(sheet) = page.composed.as_deref() else { continue };
            let map = laid.maps[sheet.half.unwrap_or(0).min(1)];
            for frame in sheet.frames.iter().filter(|f| f.facing.is_none()) {
                let Some(order) = laid.template.frame_index(&frame.name) else { continue };
                let ink = ink::frame(view.document(), page, frame, map);
                pieces.push(Piece { page, frame, design: &laid.template.frames()[order], order, ink });
            }
        }
        Self { view, info, laid, pieces, mm: view.styles().page.dpi / 25.4 }
    }

    fn notice(&self, piece: &Piece<'_>, overlap: Overlap, changes: Vec<OverlapChange>) -> OverlapNotice {
        OverlapNotice {
            template: self.info.template.clone(),
            fence: self.info.index,
            frame: Some(piece.frame.name.clone()),
            path: Some(piece.frame.config_path.clone()),
            overlap,
            changes,
            source: self.view.frame_source(piece.page.index, &piece.frame.name),
            page: piece.page.index,
        }
    }

    /// The ink of `under` that can be hidden and the ink of `over` that can
    /// hide it, if the second is painted later.
    fn meeting<'b>(
        &self,
        (under, below): (usize, &'b [Ink]),
        (over, above): (usize, &'b [Ink]),
        skip_lines: bool,
    ) -> Option<(Vec<&'b Ink>, Vec<&'b Ink>)> {
        let (a, b) = (&self.pieces[under], &self.pieces[over]);
        if under == over || !a.under(b) || allows(a.design) || allows(b.design) {
            return None;
        }
        // Lines set round the outline of a picture come into its box.
        let outlined = b.design["exclude"] == "push" && b.design["wrap"] == "contour";
        let hidden: Vec<_> =
            below.iter().filter(|i| i.kind != Kind::Fill && !(skip_lines && i.kind == Kind::Line)).collect();
        let covers: Vec<_> = above.iter().filter(|i| i.covers && !(outlined && i.kind == Kind::Picture)).collect();
        (!hidden.is_empty() && !covers.is_empty()).then_some((hidden, covers))
    }

    fn rect(&self, i: usize) -> Rect {
        let Piece { page, frame, .. } = &self.pieces[i];
        let half = page.composed.as_ref().and_then(|c| c.half).unwrap_or(0).min(1);
        self.laid.maps[half].bounds(frame.bounds())
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.pieces.iter().position(|p| &*p.frame.name == name)
    }

    /// The box that holds a frame: the one it hangs from by a point that
    /// lies in it.
    fn host(&self, i: usize) -> Option<Host> {
        let design = self.pieces[i].design;
        let name = anchor(design)?;
        let edge = design["placement"]["anchor"]["edge"].as_str().unwrap_or_default();
        if edge.starts_with("align-") || ["right-of", "left-of", "below", "above"].contains(&edge) {
            return None;
        }
        let (edge_of, rect): (fn(Arc<str>) -> FrameEdge, _) = match self.position(name) {
            Some(j) if allows(self.pieces[j].design) => return None,
            Some(j) => (FrameEdge::Frame, self.rect(j)),
            None => (FrameEdge::Group, self.laid.groups.iter().find(|(n, _)| &**n == name)?.1),
        };
        let (mut point, ..) = pins(edge, rect, true);
        let styles = self.view.styles();
        let offset = |v: &Value| {
            if v.is_object() { pixels(v, styles.page.dpi, styles.body.text.size).unwrap_or(0.) } else { 0. }
        };
        point.x += offset(&design["placement"]["offset"]["x"]);
        point.y += offset(&design["placement"]["offset"]["y"]);
        let near = rect.expand(0.5);
        let inside = (near.x..=near.right()).contains(&point.x) && (near.y..=near.bottom()).contains(&point.y);
        inside.then(|| Host { edge: edge_of(name.into()), rect })
    }

    fn covered(&self, cancel: &CancellationToken, out: &mut Vec<OverlapNotice>) -> Result<BTreeSet<(usize, usize)>> {
        struct Pair<'b> {
            under: usize,
            over: usize,
            area: f64,
            hidden: Vec<&'b Ink>,
            covers: Vec<&'b Ink>,
            all: Vec<&'b Ink>,
        }
        let depth = DEPTH * self.mm;
        let mut found = vec![];
        for under in 0..self.pieces.len() {
            cancel.check()?;
            for over in 0..self.pieces.len() {
                let ink = |i: usize| (i, self.pieces[i].ink.as_slice());
                let Some((below, all)) = self.meeting(ink(under), ink(over), false) else { continue };
                let mut pair = Pair { under, over, area: 0., hidden: vec![], covers: vec![], all };
                for i in below {
                    let cuts = ink::cuts(i, pair.all.iter().copied(), depth);
                    if cuts.is_empty() {
                        continue;
                    }
                    pair.area += ink::area(&cuts.iter().map(|c| c.0).collect::<Vec<_>>());
                    pair.hidden.push(i);
                    pair.covers.extend(cuts.iter().map(|c| c.1));
                }
                pair.area = tenth(pair.area / (self.mm * self.mm));
                if pair.area >= AREA {
                    found.push(pair);
                }
            }
        }
        let known: BTreeSet<_> = found.iter().map(|p| (p.under, p.over)).collect();
        for pair in found {
            let (a, b) = (&self.pieces[pair.under], &self.pieces[pair.over]);
            let mut changes = vec![];
            // Painted under it, the other frame is hidden in turn where this
            // one is opaque.
            let swaps = a.ink.iter().filter(|i| i.covers && !i.kind.text()).any(|i| {
                let cut = |c: &&Ink| i.bounds.intersection(c.bounds);
                pair.all.iter().filter_map(cut).any(|r| r.width >= depth && r.height >= depth)
            });
            if !swaps {
                changes.push(OverlapChange::Layer {
                    path: format!("{}/layer", b.frame.config_path),
                    value: a.frame.layer - 1.,
                });
            }
            let straight = b.frame.rotate == 0. && b.frame.writing == self.view.styles().page.writing;
            if pair.hidden.iter().any(|i| i.kind == Kind::Line) && b.design["exclude"] != "push" && straight {
                changes.push(OverlapChange::Push { path: format!("{}/exclude", b.frame.config_path) });
            }
            let moved = self.movers(pair.over);
            if !moved.contains(&pair.under)
                && let Some((dx, dy)) =
                    self.clearing(&pair.hidden, &pair.covers, &moved, &known, (pair.under, pair.over))
            {
                changes.push(OverlapChange::Move { frame: b.frame.name.clone(), dx, dy });
            }
            let words = pair.hidden.iter().filter(|i| i.kind.text()).map(|i| &*i.text);
            let picture = pair.hidden.iter().find(|i| i.kind == Kind::Picture && !i.text.is_empty());
            let overlap = Overlap::Covered {
                by: b.frame.name.clone(),
                by_path: b.frame.config_path.clone(),
                area: pair.area,
                text: excerpt(words),
                picture: picture.map(|i| i.text.clone()),
            };
            out.push(self.notice(a, overlap, changes));
        }
        Ok(known)
    }

    fn frames(&self, cancel: &CancellationToken, out: &mut Vec<OverlapNotice>) -> Result<()> {
        let known = self.covered(cancel, out)?;
        self.outside(&known, out);
        Ok(())
    }

    fn outside(&self, known: &BTreeSet<(usize, usize)>, out: &mut Vec<OverlapNotice>) {
        let least = EXCESS * self.mm;
        for (i, piece) in self.pieces.iter().enumerate() {
            if allows(piece.design) || piece.ink.is_empty() {
                continue;
            }
            let [trim, bleed] = self.laid.sheet;
            let boxes = |text: bool| piece.ink.iter().filter(move |i| i.kind.text() == text).map(|i| i.bounds);
            let words = Limits::new(boxes(true), trim);
            let rest = Limits::new(boxes(false), bleed);
            let (edge, page) =
                if words.max() >= rest.max() { (FrameEdge::Trim, words) } else { (FrameEdge::Bleed, rest) };
            let host = self.host(i).map(|h| (h.edge, Limits::new(piece.ink.iter().map(|i| i.bounds), h.rect)));
            for (edge, past) in [(edge, page)].into_iter().chain(host) {
                if past.max() < least {
                    continue;
                }
                let changes = self.inward(i, &edge, &past, known);
                let sides = past.sides.map(|v| (v >= least).then(|| tenth(v / self.mm)));
                let excess = tenth(past.max() / self.mm);
                out.push(self.notice(piece, Overlap::Outside { past: edge, excess, sides }, changes));
            }
        }
    }
}

impl Snapshot {
    /// Frames of composed pages that hide each other or run past what holds
    /// them, and decoration that lies on their words. `overlap: "allow"` on
    /// a frame or on an element of the decoration takes it out.
    pub fn overlap_notices(&self) -> Vec<OverlapNotice> {
        self.overlap_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Self::overlap_notices]. No layout work is
    /// performed.
    pub fn overlap_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<OverlapNotice>> {
        let mut out = vec![];
        for page in self.pages() {
            cancel.check()?;
            let Some(info) = page.composed.as_deref().filter(|c| c.half != Some(1)) else { continue };
            let halves = self.halves(page, info);
            let sheet = Sheet::new(self, info, &halves);
            sheet.frames(cancel, &mut out)?;
            for page in halves {
                sheet.decoration(page, &mut out);
            }
        }
        Ok(out)
    }

    fn halves<'a>(&'a self, first: &'a Page, info: &ComposedPage) -> Vec<&'a Page> {
        let second = info.half.and_then(|_| self.page(first.index + 1));
        [first].into_iter().chain(second).collect()
    }

    /// The frames of the sheet that starts on a page, without its decoration.
    pub(super) fn frame_overlaps(&self, first: &Page) -> Vec<OverlapNotice> {
        let mut out = vec![];
        if let Some(info) = first.composed.as_deref() {
            let halves = self.halves(first, info);
            _ = Sheet::new(self, info, &halves).frames(&CancellationToken::new(), &mut out);
        }
        out
    }
}
