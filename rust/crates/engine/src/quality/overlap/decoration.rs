//! The decoration of a template against the frames of its page, and against
//! itself where it asks for it.
use super::{
    AREA, DEPTH, Overlap, OverlapNotice, Sheet, allows, excerpt, ink,
    ink::{Ink, Kind},
    tenth,
};
use crate::{
    Page, Rect, Transform,
    style::array,
    vdt::{Decoration, DecorationSource, RunningElement},
};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

/// An element with its name, whether it is painted over the frames, and its
/// settings.
type Placed<'a> = (&'a RunningElement, (&'a Arc<str>, bool, &'a Value));

/// The words of an element where they are painted.
fn words(page: &Page, e: &RunningElement) -> Vec<Ink> {
    let map = e.effect.as_ref().map_or(Transform::IDENTITY, |x| x.rotation(e.bounds));
    let lines = page.decorations[e.decorations.clone()].iter().filter_map(|d| match d {
        Decoration::Text(line) => Some(line),
        _ => None,
    });
    let ink = |line| {
        let bounds = map.bounds(ink::lettering(line)?);
        Some(Ink { bounds, kind: Kind::Fixed, text: line.text().into(), covers: true, shape: None })
    };
    lines.filter_map(ink).collect()
}

impl Sheet<'_> {
    fn element<'b>(&'b self, e: &'b RunningElement) -> Option<(&'b Arc<str>, bool, &'b Value)> {
        let DecorationSource::Template { id: Some(id), over } = &e.source else { return None };
        let list = array(&self.laid.template.settings()["decoration"]["elements"]);
        Some((id, *over, list.get(e.ordinal)?))
    }

    pub(super) fn decoration(&self, page: &Page, out: &mut Vec<OverlapNotice>) {
        let depth = DEPTH * self.mm;
        let square = self.mm * self.mm;
        let elements: Vec<_> = page.running.iter().filter_map(|e| Some((e, self.element(e)?))).collect();
        let texts: Vec<_> = elements
            .iter()
            .filter(|(_, (.., design))| design["kind"] == "text" && !allows(design))
            .map(|(e, (id, over, _))| (*e, *id, *over, words(page, e)))
            .filter(|(.., ink)| !ink.is_empty())
            .collect();
        let own = self.pieces.iter().filter(|p| p.page.index == page.index && !allows(p.design));
        for piece in own.filter(|_| !texts.is_empty()) {
            // Read again on the page, where the decoration stands.
            let ink = ink::frame(self.view.document(), page, piece.frame, Transform::IDENTITY, true);
            for (e, id, over, words) in &texts {
                // Two texts on each other read as neither. A fill or a
                // picture hides only what is painted before it.
                let hides = |i: &&Ink| i.kind.text() || i.covers && !*over && piece.frame.layer >= 0.;
                let mut area = 0.;
                let mut shown = vec![];
                let mut hit: Vec<&Ink> = vec![];
                for word in words {
                    let cuts = ink::cuts(word, ink.iter().filter(hides), depth);
                    if cuts.is_empty() {
                        continue;
                    }
                    area += ink::area(&cuts.iter().map(|c| c.0).collect::<Vec<_>>());
                    shown.push(&*word.text);
                    for (_, i) in cuts {
                        if i.kind.text() && !hit.iter().any(|h| std::ptr::eq(*h, i)) {
                            hit.push(i);
                        }
                    }
                }
                let area = tenth(area / square);
                if area < AREA {
                    continue;
                }
                let overlap = Overlap::Decoration {
                    element: (*id).clone(),
                    element_path: e.config_path(),
                    words: excerpt(shown.into_iter()).unwrap_or_default(),
                    text: excerpt(hit.iter().map(|i| &*i.text)),
                    area,
                };
                out.push(self.notice(piece, overlap, vec![]));
            }
        }
        self.apart(page, &elements, out);
    }

    /// Elements that ask to be kept off others.
    fn apart(&self, page: &Page, elements: &[Placed<'_>], out: &mut Vec<OverlapNotice>) {
        let round = |v: f64| tenth(v).max(0.1);
        let mut seen = BTreeSet::new();
        for (a, (id, _, design)) in elements {
            for name in array(&design["avoidOverlapWith"]).iter().filter_map(Value::as_str) {
                let Some((b, (other, ..))) = elements.iter().find(|(_, (n, ..))| &***n == name) else { continue };
                if other == id || !seen.insert((id.min(other), id.max(other))) {
                    continue;
                }
                let (p, q): (Rect, Rect) = (a.bounds, b.bounds);
                let Some(cut) = p.intersection(q).filter(|r| r.width > 1e-6 && r.height > 1e-6) else { continue };
                // Both pages of a spread have its decoration.
                if self.info.half.is_some() && !(page.trim.x..page.trim.right()).contains(&cut.center().x) {
                    continue;
                }
                let ways = [
                    ("up", p.bottom() - q.y),
                    ("down", q.bottom() - p.y),
                    ("left", p.right() - q.x),
                    ("right", q.right() - p.x),
                ];
                let (direction, px) = ways.into_iter().reduce(|x, y| if y.1 < x.1 { y } else { x }).unwrap_or_default();
                let overlap = Overlap::Elements {
                    element: (*id).clone(),
                    element_path: a.config_path(),
                    other: (*other).clone(),
                    other_path: b.config_path(),
                    area: round(cut.width * cut.height / (self.mm * self.mm)),
                    direction,
                    distance: round(px / self.mm),
                    distance_pt: round(px / self.view.styles().page.dpi * 72.),
                };
                out.push(OverlapNotice {
                    template: self.info.template.clone(),
                    fence: self.info.index,
                    frame: None,
                    path: None,
                    overlap,
                    changes: vec![],
                    source: self.view.page_source(page.index),
                    page: page.index,
                });
            }
        }
    }
}
