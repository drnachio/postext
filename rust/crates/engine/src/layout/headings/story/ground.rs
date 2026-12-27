//! What a design paints behind its words, and which of its pieces belong
//! together there. A story has no frames, so a colour that covers the sheet
//! is its ground, any other box is a band around the pieces printed on it,
//! and a band across the foot of a coloured sheet is the foot of the page.
use super::{Content, Element, Label, Rect};
use crate::Color;

/// A box in one colour.
pub(crate) struct Fill {
    pub bounds: Rect,
    pub color: Color,
    /// A thin strip right under the box, and its thickness.
    pub edge: Option<(Color, f64)>,
}

/// The sheet of a design, in the frame that its pieces are placed in.
pub(crate) struct Sheet {
    pub page: Rect,
    /// The room of the text.
    pub area: Rect,
    /// How far down the design says that it reaches.
    pub depth: f64,
    /// The boxes with a colour, in the order that they are painted.
    pub fills: Vec<Fill>,
    /// The box that covers the sheet.
    pub ground: Option<usize>,
    /// Boxes painted on the ground around the pieces of the design.
    pub loose: Vec<usize>,
    /// The band at the foot of the sheet, and what it prints.
    pub foot: Option<(usize, Vec<Element>)>,
    pub mm: f64,
}

/// A short figure set beside the other pieces of its band.
#[derive(Clone, Copy)]
pub(crate) struct Side {
    pub right: bool,
    pub width: f64,
}

/// The middle of one box lies in another.
fn covers(outer: Rect, inner: Rect) -> bool {
    outer.contains(inner.center())
}

pub(super) fn label(e: &Element) -> Option<&Label> {
    match &e.content {
        Content::Title { label, .. } | Content::Label(label) => Some(label),
        _ => None,
    }
}

/// About the width of a letter of a display face, in ems.
fn em(c: char) -> f64 {
    let wide = matches!(u32::from(c), 0x2e80..=0xa4cf | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60 | 0x20000..=0x3ffff);
    if wide { 1. } else { 0.6 }
}

/// Keeps the longest word of a label on one line, and a numeral that fills
/// half a page at the size that every editor can set on a line.
pub(super) fn fit(label: &mut Label, width: f64, dpi: f64) {
    let longest = label.text.split_whitespace().map(|w| w.chars().map(em).sum::<f64>()).fold(1., f64::max);
    let text = &mut label.style.text;
    let size = text.size.min(width * 0.95 / longest).min(dpi).max(1.);
    if size < text.size {
        let ratio = size / text.size;
        text.leading *= ratio;
        text.tracking *= ratio;
        text.size = size;
    }
}

impl Sheet {
    /// Whether a box takes the whole sheet, nearly.
    fn filled(&self, r: Rect) -> bool {
        r.width >= self.page.width * 0.9 && r.height >= self.page.height * 0.85
    }
    fn at_foot(&self, r: Rect) -> bool {
        self.ground.is_some()
            && r.bottom() >= self.page.bottom() - self.mm
            && r.x <= self.page.x + self.mm
            && r.width >= self.page.width * 0.98
            && r.y > self.page.y + self.page.height * 0.5
    }
    fn band(&self, r: Rect) -> Option<usize> {
        let held = |i: &usize| {
            let fill = self.fills[*i].bounds;
            Some(*i) != self.ground && !self.at_foot(fill) && covers(fill, r)
        };
        (0..self.fills.len()).rev().find(held)
    }
    /// The band under a place of the sheet.
    pub fn band_at(&self, x: f64, y: f64) -> Option<usize> {
        self.band(Rect::new(x, y, 0., 0.))
    }

    /// Gives each piece its band and what it is printed on.
    pub(super) fn settle(&mut self, items: &mut Vec<Element>, vertical: bool, rtl: bool) {
        self.ground = (0..self.fills.len()).find(|&i| !vertical && self.filled(self.fills[i].bounds));
        for e in items.iter_mut() {
            e.band = self.band(e.bounds);
        }
        let text = |e: &Element| label(e).is_some();
        let bottom = self.area.bottom() + 2. * self.mm;
        let behind = items.iter().position(|e| {
            matches!(e.content, Content::Image(_))
                && e.band.is_none()
                && self.filled(e.bounds)
                && items
                    .iter()
                    .all(|t| !text(t) || covers(e.bounds, t.bounds) && (vertical || t.bounds.bottom() <= bottom))
        });
        let picture = behind.map(|i| {
            items[i].behind = true;
            items[i].bounds
        });
        for e in items.iter_mut() {
            // The colours of a picture are not known. It is the ground of its
            // words, which keep the ink they have on it.
            e.on = match (e.band, picture) {
                (Some(i), _) => Some(self.fills[i].color),
                (None, Some(p)) if covers(p, e.bounds) => Some(Color::BLACK),
                _ => self.ground.map(|i| self.fills[i].color),
            };
        }
        // A rule in the margins is furniture, and a pale one shows nothing.
        items.retain(|e| {
            !matches!(e.content, Content::Rule { .. })
                || e.bounds.width >= 3. * self.mm
                    && e.bounds.y >= self.area.y - 2. * self.mm
                    && e.bounds.y <= self.area.bottom()
        });
        self.take_foot(items);
        let top = items.first().map_or(self.page.bottom(), |e| e.bounds.y);
        if self.ground.is_some() {
            for (i, fill) in self.fills.iter().enumerate() {
                let used = Some(i) == self.ground || self.foot.as_ref().is_some_and(|(n, _)| *n == i);
                let r = fill.bounds;
                let empty = || !items.iter().any(|e| covers(r, e.bounds)) && r.bottom() <= top;
                if !used && r.width > 0. && r.height > 0. && (self.at_foot(r) || empty()) {
                    self.loose.push(i);
                }
            }
        }
        if !vertical {
            self.set_beside(items, rtl);
        }
        self.edges();
    }

    /// Takes the words that a band at the foot of the sheet prints.
    fn take_foot(&mut self, items: &mut Vec<Element>) {
        let band = |&i: &usize| Some(i) != self.ground && self.at_foot(self.fills[i].bounds);
        let Some(i) = (0..self.fills.len()).find(band) else { return };
        let bounds = self.fills[i].bounds;
        let own = |e: &Element| covers(bounds, e.bounds);
        let words = |e: &Element| matches!(e.content, Content::Label(_) | Content::Rule { .. });
        if !items.iter().any(own) || !items.iter().filter(|e| own(e)).all(words) {
            return;
        }
        let (mut foot, rest): (Vec<_>, Vec<_>) = items.drain(..).partition(own);
        for e in &mut foot {
            e.on = Some(self.fills[i].color);
        }
        *items = rest;
        self.foot = Some((i, foot));
    }

    /// A numeral as tall as the lines at its side stands beside them, not
    /// above them.
    fn set_beside(&self, items: &mut Vec<Element>, rtl: bool) {
        for band in 0..self.fills.len() {
            let run: Vec<usize> = (0..items.len()).filter(|&i| items[i].band == Some(band)).collect();
            let Some((at, side)) = self.figure(items, &run) else { continue };
            let mut e = items.remove(at);
            e.side = Some(side);
            let rest: Vec<usize> = (0..items.len()).filter(|&i| items[i].band == Some(band)).collect();
            // The cells are read from the side that the lines start on.
            let to = if side.right == rtl { rest[0] } else { rest[rest.len() - 1] + 1 };
            items.insert(to, e);
        }
    }

    fn figure(&self, items: &[Element], run: &[usize]) -> Option<(usize, Side)> {
        run.iter().find_map(|&i| {
            let e = &items[i];
            let Content::Label(l) = &e.content else { return None };
            let count = l.text.chars().count();
            if count > 4 || l.text.contains('\n') || !l.text.chars().any(char::is_alphanumeric) {
                return None;
            }
            let right = match l.align {
                "right" => true,
                "left" => false,
                _ => return None,
            };
            let (size, b) = (l.style.text.size, e.bounds);
            let level = || {
                run.iter().filter(|&&j| j != i).map(|&j| &items[j]).filter(|o| {
                    let middle = o.bounds.center().y;
                    middle > b.y && middle < b.bottom()
                })
            };
            let small = |o: &Element| label(o).map_or(0., |l| l.style.text.size) * 2. <= size;
            if level().count() < 2 || !level().all(small) {
                return None;
            }
            // The letters as they are drawn on the sheet, clear of the rest.
            let ink = count as f64 * l.drawn * 0.6;
            let from = if right { b.right() - ink } else { b.x };
            let near = 5. * self.mm;
            if level().any(|o| o.bounds.x < from + ink - near && o.bounds.right() > from + near) {
                return None;
            }
            let room = (self.area.width - 8. * self.mm) / 3.;
            let width = (count as f64 * size * 0.6 * 1.15 + 6. * self.mm).min(room);
            Some((i, Side { right, width }))
        })
    }

    /// A thin strip under a band is its lower edge.
    fn edges(&mut self) {
        for i in 0..self.fills.len() {
            let r = self.fills[i].bounds;
            let strip = self.fills.iter().enumerate().find(|(j, f)| {
                let b = f.bounds;
                *j != i
                    && b.height > 0.
                    && b.height <= 4. * self.mm
                    && (b.y - r.bottom()).abs() <= self.mm
                    && b.width >= r.width * 0.8
                    && b.x <= r.x + self.mm
            });
            self.fills[i].edge = strip.map(|(_, f)| (f.color, f.bounds.height));
        }
    }

    /// Marks the labels that stand on the line of the one before them.
    pub(super) fn join(&self, items: &mut [Element], taken: impl Fn(usize) -> bool) {
        for i in 1..items.len() {
            let (a, b) = (&items[i - 1], &items[i]);
            let apart = taken(i) || taken(i - 1) || a.side.is_some() || b.side.is_some() || a.band != b.band;
            let joined = !apart && self.same_line(a, b);
            items[i].joined = joined;
        }
    }

    fn same_line(&self, a: &Element, b: &Element) -> bool {
        let (Content::Label(p), Content::Label(q)) = (&a.content, &b.content) else { return false };
        let (r, s) = (a.bounds, b.bounds);
        let (x, y) = (p.style.text.size, q.style.text.size);
        // The tops are level, or the small one stands within the tall one.
        let shared = r.bottom().min(s.bottom()) - r.y.max(s.y);
        let level =
            (r.y - s.y).abs() <= 2. * self.mm || x.max(y) <= 3. * x.min(y) && shared >= 0.6 * r.height.min(s.height);
        let short = |l: &Label| {
            !l.text.contains('\n') && l.text.chars().count() as f64 * l.style.text.size * 0.55 <= self.area.width * 0.45
        };
        let over = r.x < s.right() && s.x < r.right();
        level && short(p) && short(q) && (!over || p.align != q.align)
    }

    /// The room that a design which ends in a band leaves under it.
    pub fn after(&self, band: usize, line: f64) -> f64 {
        let fill = &self.fills[band];
        let bottom = fill.bounds.bottom() + fill.edge.map_or(0., |(_, h)| h);
        if bottom > self.area.bottom() - 20. * self.mm {
            return 0.;
        }
        let mut end = if self.depth > 0. { self.area.y + self.depth } else { bottom };
        for f in &self.fills {
            if (bottom - self.mm..=bottom + 4. * self.mm).contains(&f.bounds.y) {
                end = end.max(f.bounds.bottom());
            }
        }
        (end - bottom).max(line).min(12. * self.mm)
    }
}
