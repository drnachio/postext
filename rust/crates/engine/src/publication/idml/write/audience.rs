//! Match the two compositions of a classroom master before writing either
//! audience to a conditional range. A failed match leaves the first layout
//! untouched, including its warnings.
use super::{
    Writer,
    conditions::Mark,
    fields::chip_box,
    input::{Item, Rectangle, Sheet, Text},
    runs::Row,
};
use crate::{CancellationToken, Rect, Result};
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct Alternative {
    pub id: usize,
    pub text: Text,
    pub marks: [Arc<Mark>; 2],
    pub background: Option<Rectangle>,
    pub shapes: Vec<Shape>,
    pub right: bool,
}

#[derive(Debug)]
pub(super) struct Shape {
    pub line: usize,
    pub run: usize,
    pub sides: [Rectangle; 2],
}

fn near(x: f64, y: f64) -> bool {
    (x - y).abs() < 0.001
}

fn same(a: Rect, b: Rect) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.width, b.width) && near(a.height, b.height)
}

fn backing(items: &[Item], i: usize, t: &Text) -> Option<Rectangle> {
    let Item::Rect(r) = items.get(i.checked_sub(1)?)? else { return None };
    (r.rotate == 0. && r.link.is_none() && same(r.rect, t.bbox)).then(|| r.clone())
}

/// The words agree for many answers whose only visible difference is
/// the frame drawn around them. A condition on the words alone leaves
/// that drawing on the spread.
fn compare(a: &Text, b: &Text) -> Option<(bool, Vec<Shape>)> {
    if a.key() != b.key()
        || a.role != b.role
        || a.paragraph_style != b.paragraph_style
        || a.lines.len() != b.lines.len()
    {
        return None;
    }
    let mut changed = false;
    let mut shapes = Vec::new();
    for (line, (l, r)) in a.lines.iter().zip(&b.lines).enumerate() {
        if !near(l.baseline, r.baseline) || !near(l.line_height, r.line_height) || l.align != r.align {
            return None;
        }
        changed |= l.text != r.text;
        if !l.runs.iter().chain(&r.runs).any(|p| p.inline.as_ref().is_some_and(|s| s.kind == "chip")) {
            continue;
        }
        if l.runs.len() != r.runs.len() {
            return None;
        }
        for (run, (p, q)) in l.runs.iter().zip(&r.runs).enumerate() {
            fn paint(v: &super::input::Run) -> Option<&serde_json::Value> {
                v.inline.as_deref().filter(|s| s.kind == "chip").and_then(|s| s.paint.as_ref())
            }
            let (left, right) = match (paint(p), paint(q)) {
                (None, None) => continue,
                (Some(left), Some(right)) => (left, right),
                _ => return None,
            };
            changed |= p.text != q.text || p.named_style != q.named_style || p.color != q.color;
            if left == right {
                continue;
            }
            let sides = [chip_box(p, l.baseline, left), chip_box(q, r.baseline, right)];
            if !same(sides[0].rect, sides[1].rect) {
                return None;
            }
            shapes.push(Shape { line, run, sides });
        }
    }
    Some((changed, shapes))
}

/// A cell can also contain a gap. Leave the warning in place if
/// an answer changes inside a table that has no anchor of its own.
fn same_art(page: &Sheet, other: &Sheet, i: usize) -> bool {
    match (&page.items[i], &other.items[i]) {
        (Item::Image(x), Item::Image(y)) => x == y,
        (Item::Path(x), Item::Path(y)) => x == y,
        (Item::Rule(x), Item::Rule(y)) => x == y,
        (Item::Rect(x), Item::Rect(y)) => {
            x == y
                || (!same(x.rect, y.rect)
                    && page.items.get(i + 1).and_then(Item::text).is_some_and(|v| same(v.bbox, x.rect))
                    && other.items.get(i + 1).and_then(Item::text).is_some_and(|v| same(v.bbox, y.rect)))
        }
        (Item::Table(x), Item::Table(y)) => {
            same(x.rect, y.rect)
                && x.cells.len() == y.cells.len()
                && x.cells.iter().zip(&y.cells).all(|(l, r)| {
                    l.row == r.row
                        && l.col == r.col
                        && same(l.rect, r.rect)
                        && l.image == r.image
                        && l.background == r.background
                        && match (&l.item, &r.item) {
                            (None, None) => true,
                            (Some(a), Some(b)) => {
                                compare(a, b).is_some_and(|(changed, shapes)| !changed && shapes.is_empty())
                            }
                            _ => false,
                        }
                })
        }
        _ => false,
    }
}

fn changes(page: &Sheet, other: &Sheet, marks: &[Arc<Mark>; 2], first: usize) -> Option<Vec<(usize, Alternative)>> {
    if page.index != other.index
        || page.items.len() != other.items.len()
        || page.vertical
        || page.rtl
        || !same(page.trim(), other.trim())
        || page.dpi != other.dpi
    {
        return None;
    }
    let mut pairs = Vec::new();
    for (i, (a, b)) in page.items.iter().zip(&other.items).enumerate() {
        let (Item::Text(t), Item::Text(u)) = (a, b) else {
            if !same_art(page, other, i) {
                return None;
            }
            continue;
        };
        let (changed, shapes) = compare(t, u)?;
        if !changed && shapes.is_empty() {
            if !same(t.bbox, u.bbox) {
                return None;
            }
            continue;
        }
        // Never guess a conjunction for an already conditional answer,
        // or move an interactive field into a hidden range.
        for text in [t, u] {
            if text.frame.is_some()
                || text.halo.is_some()
                || text.rotate != 0.
                || text.lines.is_empty()
                || text.lines.iter().any(|l| {
                    l.vertical
                        || l.rtl
                        || l.runs.iter().any(|r| {
                            r.cuts.iter().any(|c| c.mark.is_some())
                                || r.href.is_some()
                                || r.page_link.is_some()
                                || r.inline.as_ref().is_some_and(|item| item.kind != "chip" || item.field.is_some())
                        })
                })
            {
                return None;
            }
        }
        let mut background = None;
        let mut right = false;
        if !same(t.bbox, u.bbox) {
            if !near(t.bbox.y, u.bbox.y) || !near(t.bbox.height, u.bbox.height) || t.lines.len() != 1 {
                return None;
            }
            if backing(&page.items, i, t).is_some() {
                background = Some(backing(&other.items, i, u)?);
            } else if matches!(t.role.as_str(), "header" | "footer") && near(t.bbox.right(), u.bbox.right()) {
                right = true;
            } else {
                return None;
            }
        }
        if !shapes.is_empty() && (background.is_some() || right || t.role != "body") {
            return None;
        }
        let alt =
            Alternative { id: first + pairs.len(), text: u.clone(), marks: marks.clone(), background, shapes, right };
        pairs.push((i, alt));
    }
    Some(pairs)
}

pub(super) fn pair(
    pages: &mut [Sheet],
    mut other: impl Iterator<Item = Result<Sheet>>,
    marks: &[Arc<Mark>; 2],
    cancel: &CancellationToken,
) -> Result<usize> {
    let mut matched = Vec::new();
    for (n, a) in pages.iter().enumerate() {
        cancel.check()?;
        let Some(Ok(b)) = other.next() else {
            cancel.check()?;
            return Ok(0);
        };
        let Some(pairs) = changes(a, &b, marks, matched.len()) else { return Ok(0) };
        matched.extend(pairs.into_iter().map(|(i, alt)| (n, i, alt)));
    }
    let count = matched.len();
    for (n, i, alt) in matched {
        if let Item::Text(t) = &mut pages[n].items[i] {
            t.alternate = Some(Arc::new(alt));
        }
    }
    Ok(count)
}

impl Writer<'_> {
    pub(super) fn alternative<'a>(&self, t: &'a Text) -> Option<&'a Alternative> {
        if self.switching { t.alternate.as_deref() } else { None }
    }

    /// Keep a shared prefix and suffix editable once. The middle may be
    /// empty on one side, or have a different number of styled pieces.
    pub(super) fn alternate_rows(&mut self, rows: &mut [Row], t: &Text, declared_tabs: bool, edge: f64) {
        let Some(alt) = self.alternative(t).filter(|v| v.background.is_none()) else { return };
        let other = self.rows(&alt.text, true, declared_tabs, edge);
        for (row, b) in rows.iter_mut().zip(other) {
            let a = &mut row.pieces;
            let mut b = b.pieces;
            let start = a.iter().zip(&b).take_while(|(l, r)| l == r).count();
            let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(l, r)| l == r).count();
            let to = a.len() - end;
            for x in &mut a[start..to] {
                x.mark = Some(alt.marks[0].clone())
            }
            let stop = b.len() - end;
            let add = b.drain(start..stop).map(|mut x| {
                x.mark = Some(alt.marks[1].clone());
                x
            });
            a.splice(to..to, add);
        }
        self.paired.insert(alt.id);
    }
}

impl Writer<'_> {
    /// A right-aligned running head needs room for the longer of the
    /// two names. Keep the outside edge where both layouts put it.
    pub(super) fn edition_label(&self, entry: &mut super::story::Entry<'_>) {
        let Some(alt) = self.alternative(&entry.text).filter(|a| a.right) else { return };
        let both = entry.text.bbox.union(alt.text.bbox);
        let t = entry.text.to_mut();
        t.bbox = both;
        for l in &mut t.lines {
            l.align = "right".into();
            l.x = both.x;
            l.width = both.width;
        }
    }

    /// Keep a ring below the letters it encircles. InDesign paints an
    /// anchored object over its host, so the preceding row of the same
    /// exercise carries it if both frames are on this page.
    pub(super) fn answer_marks(
        &mut self,
        page: &Sheet,
        thread: &[bool],
        master: &[bool],
    ) -> std::collections::HashMap<usize, String> {
        let mut anchors = std::collections::HashMap::new();
        if !self.switching {
            return anchors;
        }
        for (i, item) in page.items.iter().enumerate() {
            let Some(t) = item.text() else { continue };
            let Some(alt) = self.alternative(t) else { continue };
            for shape in &alt.shapes {
                let ring = shape.sides.iter().any(|r| r.fill.is_none() && r.stroke.is_none());
                let preceding = i.checked_sub(1).and_then(|j| {
                    let prev = page.items[j].text()?;
                    (ring
                        && !thread[j]
                        && !master[j]
                        && prev.frame.is_none()
                        && prev.rotate == 0.
                        && !prev.lines.is_empty()
                        && !prev.vertical()
                        && prev.role == "body"
                        && prev.paragraph_style.as_deref().is_some_and(|s| s.starts_with("__postext-ex-"))
                        && near(prev.bbox.x, t.bbox.x)
                        && near(prev.bbox.width, t.bbox.width))
                    .then_some((j, prev))
                });
                let (index, host) = preceding.unwrap_or((i, t));
                for (rect, mark) in shape.sides.iter().zip(&alt.marks) {
                    let mut xml = self.rectangle(rect, None);
                    if let Some(end) = xml.strip_suffix("</Rectangle>") {
                        let x = rect.rect.x - host.bbox.center().x;
                        let y = rect.rect.y - host.lines[0].baseline;
                        xml.insert_str(end.len(), &super::thread::setting(false, x, y, self.k));
                        super::thread::object(Some(mark), anchors.entry(index).or_default(), &xml)
                    }
                }
            }
        }
        anchors
    }
}
