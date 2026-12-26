//! The running head or foot of one kind of page: its texts on lines, each
//! held at its place by a tab stop, and the rules between them.
//!
//! The words are not measured. Every editor sets them in the face it has,
//! so their width is a guess that only says which texts share a line.
use crate::{Color, Rect, layout::furniture::flowing::Hold, publication::word::twips};
use std::fmt::Write;

/// Texts set one after another on a line.
struct Group {
    hold: Hold,
    bounds: Rect,
    /// The room that a space takes in them.
    em: f64,
    runs: String,
}

impl Group {
    /// Where the line holds it.
    fn at(&self) -> f64 {
        match self.hold {
            Hold::Left => self.bounds.x,
            Hold::Middle => self.bounds.center().x,
            Hold::Right => self.bounds.right(),
        }
    }
}

/// A text of the design, with its words as they are written.
pub(super) struct Item {
    pub hold: Hold,
    /// Where its words stand, and not the box it was given.
    pub bounds: Rect,
    pub em: f64,
    pub beside: bool,
    pub runs: String,
}

/// A horizontal rule, `size` eighths of a point thick.
pub(super) struct Rule {
    pub bounds: Rect,
    pub size: i64,
    pub color: String,
}

enum Strip {
    Row { top: f64, bottom: f64, groups: Vec<Group> },
    Rule(Rule),
}

impl Strip {
    fn top(&self) -> f64 {
        match self {
            Self::Row { top, .. } => *top,
            Self::Rule(r) => r.bounds.y,
        }
    }
    fn bottom(&self) -> f64 {
        match self {
            Self::Row { bottom, .. } => *bottom,
            Self::Rule(r) => r.bounds.bottom(),
        }
    }
}

/// One part of the file, before its distance to the edge is known.
pub(super) struct Band {
    pub header: bool,
    pub rtl: bool,
    pub dpi: f64,
    /// The text area and the height of the page.
    pub area: Rect,
    pub height: f64,
    pub items: Vec<Item>,
    pub rules: Vec<Rule>,
    /// Boxes of one colour drawn on the page, behind its text.
    pub painted: Vec<(Rect, Color)>,
    /// Paragraphs with a place of their own beside the text.
    pub frames: String,
    strips: Vec<Strip>,
}

/// Points between a paragraph and its border that Word can write.
const CLEAR: f64 = 31.;

impl Band {
    pub fn new(header: bool, rtl: bool, dpi: f64, area: Rect, height: f64) -> Self {
        let (items, rules, painted, frames, strips) = Default::default();
        Self { header, rtl, dpi, area, height, items, rules, painted, frames, strips }
    }

    fn separator(&self, gap: f64, em: f64) -> &'static str {
        match (self.rtl, gap > em * 0.6) {
            (false, true) => "\u{2003}",
            (false, false) => "\u{a0}",
            // Texts of a line in Arabic must not change places.
            (true, true) => "\u{200e}\u{2003}\u{200e}",
            (true, false) => "\u{200e}\u{a0}\u{200e}",
        }
    }

    fn row(&self, mut items: Vec<Item>) -> Strip {
        let top = items.iter().map(|i| i.bounds.y).fold(f64::INFINITY, f64::min);
        let bottom = items.iter().map(|i| i.bounds.bottom()).fold(0., f64::max);
        items.sort_by(|a, b| a.bounds.center().x.total_cmp(&b.bounds.center().x));
        let mut groups: Vec<Group> = vec![];
        // The side that holds a group is that of the text it was hung from.
        let mut led = false;
        for item in items {
            if let Some(last) = groups.last_mut() {
                let gap = item.bounds.x - last.bounds.right();
                let near = gap < item.em.max(last.em) * 3.;
                if (near && (item.beside || !led)) || (gap < 0. && item.hold == last.hold) {
                    let space = self.separator(gap, item.em);
                    let _ = write!(last.runs, r#"<w:r><w:t xml:space="preserve">{space}</w:t></w:r>"#);
                    last.runs.push_str(&item.runs);
                    let x = last.bounds.x.min(item.bounds.x);
                    last.bounds.width = last.bounds.right().max(item.bounds.right()) - x;
                    last.bounds.x = x;
                    if !led {
                        last.hold = item.hold;
                    }
                    led |= !item.beside;
                    continue;
                }
            }
            led = !item.beside;
            groups.push(Group { hold: item.hold, bounds: item.bounds, em: item.em, runs: item.runs });
        }
        Strip::Row { top, bottom, groups }
    }

    /// Sets the texts on lines and the rules among them.
    pub fn arrange(&mut self) {
        let mut items = std::mem::take(&mut self.items);
        items.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y));
        let mut lines: Vec<(f64, Vec<Item>)> = vec![];
        for item in items {
            let middle = item.bounds.center().y;
            match lines.last_mut() {
                Some((bottom, line)) if middle < *bottom => {
                    *bottom = bottom.min(item.bounds.bottom());
                    line.push(item);
                }
                _ => lines.push((item.bounds.bottom(), vec![item])),
            }
        }
        let mut strips: Vec<Strip> = lines.into_iter().map(|(_, line)| self.row(line)).collect();
        for rule in std::mem::take(&mut self.rules) {
            strips.push(Strip::Rule(rule));
        }
        // A rule goes over or under a line by the half it is nearer to.
        let key = |s: &Strip| match s {
            Strip::Row { top, bottom, .. } => (top + bottom) / 2.,
            Strip::Rule(r) => r.bounds.y,
        };
        strips.sort_by(|a, b| key(a).total_cmp(&key(b)));
        self.strips = strips;
    }

    /// Nothing is printed on this page.
    pub fn is_empty(&self) -> bool {
        self.strips.is_empty() && self.painted.is_empty() && self.frames.is_empty()
    }

    /// The room before each strip. A strip that the design sets over the
    /// text of the page goes next to the others.
    fn gaps(&self) -> Vec<f64> {
        let mut last: Option<f64> = None;
        let mut out = vec![];
        for s in &self.strips {
            let over = if self.header { s.top() >= self.area.y } else { s.top() < self.area.bottom() };
            out.push(last.filter(|_| !over).map_or(0., |b| (s.top() - b).max(0.)));
            last = Some(last.map_or(s.bottom(), |b| b.max(s.bottom())));
        }
        out
    }

    /// From the edge of the page to the first line of a head, or to the
    /// last of a foot, so that all of it stays clear of the text.
    pub fn distance(&self) -> Option<f64> {
        let (first, last) = (self.strips.first()?, self.strips.last()?);
        let tall: f64 = self.strips.iter().map(|s| s.bottom() - s.top()).sum::<f64>() + self.gaps().iter().sum::<f64>();
        let (edge, room) = if self.header {
            (first.top(), self.area.y)
        } else {
            (self.height - last.bottom(), self.height - self.area.bottom())
        };
        Some(edge.min(room - tall).max(0.))
    }

    fn whole(&self, r: &Rule) -> bool {
        (r.bounds.x - self.area.x).abs() < 2. && (r.bounds.right() - self.area.right()).abs() < 2.
    }

    fn points(&self, px: f64) -> f64 {
        px * 72. / self.dpi
    }

    /// The indents and the tab stops that hold the groups of a line.
    fn stops(&self, groups: &[Group]) -> ([i64; 2], &'static str, String) {
        let t = |px: f64| twips(px, self.dpi);
        let (area, near) = (self.area, |v: i64| if v.abs() < 12 { 0 } else { v });
        let mut tabs = String::new();
        if let [only] = groups {
            let (left, right) = (near(t(only.at() - area.x)), near(t(area.right() - only.at())));
            // The side it does not hold on to has all the room there is.
            let free = |v: f64| t(v.min(0.));
            return match only.hold {
                Hold::Left => ([left, free(area.right() - only.bounds.right() - only.em)], "left", tabs),
                Hold::Right => ([free(only.bounds.x - only.em - area.x), right], "right", tabs),
                Hold::Middle => {
                    let off = near(left - right);
                    ([off.max(0), (-off).max(0)], "center", tabs)
                }
            };
        }
        let mut indents = [0; 2];
        for (i, g) in groups.iter().enumerate() {
            let at = near(t(g.at() - area.x));
            let kind = match g.hold {
                Hold::Left if i == 0 => {
                    indents[0] = at;
                    continue;
                }
                Hold::Left => "left",
                Hold::Middle => "center",
                Hold::Right => "right",
            };
            if i == 0 {
                indents[0] = t((g.bounds.x - g.em - area.x).min(0.));
            }
            let _ = write!(tabs, r#"<w:tab w:val="{kind}" w:pos="{at}"/>"#);
            indents[1] = near(t(area.right() - g.at())).min(0);
        }
        (indents, "left", format!("<w:tabs>{tabs}</w:tabs>"))
    }

    /// The part, with its nearest line at `distance` from the edge and
    /// `drawn` in its first paragraph.
    pub fn xml(&self, distance: f64, drawn: &str) -> String {
        let kind = if self.header { "Header" } else { "Footer" };
        let t = |px: f64| twips(px, self.dpi);
        let bidi = if self.rtl { r#"<w:bidi w:val="0"/>"# } else { "" };
        let gaps = self.gaps();
        let own = self.distance().unwrap_or(distance) - distance;
        let mut out = self.frames.clone();
        let mut drawn = drawn;
        let border = |edge: &str, r: &Rule, space: f64| {
            format!(
                r#"<w:{edge} w:val="single" w:sz="{}" w:space="{}" w:color="{}"/>"#,
                r.size,
                space.round().clamp(0., CLEAR),
                r.color
            )
        };
        let mut i = 0;
        while i < self.strips.len() {
            let mut before = gaps[i] + if self.header && i == 0 { own.max(0.) } else { 0. };
            let first = i;
            let mut borders = String::new();
            // A rule from side to side is the border of the line beside it.
            let row = |i: usize| match self.strips.get(i) {
                Some(Strip::Row { groups, .. }) => Some((groups, self.stops(groups))),
                _ => None,
            };
            let joins = |rule: &Rule, gap: f64, line: usize| {
                self.whole(rule) && self.points(gap) <= CLEAR && row(line).is_some_and(|(_, s)| s.0 == [0, 0])
            };
            if let Strip::Rule(r) = &self.strips[i]
                && !self.header
                && gaps.get(i + 1).is_some_and(|&gap| joins(r, gap, i + 1))
            {
                borders.push_str(&border("top", r, self.points(gaps[i + 1])));
                i += 1;
            }
            if row(i).is_some()
                && let Some(Strip::Rule(r)) = self.strips.get(i + 1)
                && joins(r, gaps[i + 1], i)
                && (self.header || borders.is_empty() && i + 2 == self.strips.len())
            {
                borders.push_str(&border("bottom", r, self.points(gaps[i + 1])));
                i += 1;
            }
            let last = i + 1 == self.strips.len();
            let after = if !self.header && last { own.max(0.) } else { 0. };
            let line = if matches!(self.strips[first], Strip::Row { .. }) { first } else { i.min(first + 1) };
            let (indents, jc, tabs, height, runs) = match &self.strips[line] {
                Strip::Row { top, bottom, groups } => {
                    let (indents, jc, tabs) = self.stops(groups);
                    let mut runs = String::new();
                    for (n, g) in groups.iter().enumerate() {
                        if n > 0 || jc == "left" && g.hold != Hold::Left {
                            runs.push_str("<w:r><w:tab/></w:r>");
                        }
                        runs.push_str(&g.runs);
                    }
                    let height = format!(r#"w:line="{}" w:lineRule="atLeast""#, t(bottom - top).max(20));
                    (indents, jc, tabs, height, runs)
                }
                Strip::Rule(r) => {
                    // A line of no height that has the rule under it.
                    borders = border("bottom", r, 0.);
                    before = (before - self.dpi / 72.).max(0.);
                    let near = |v: i64| if v.abs() < 12 { 0 } else { v };
                    let indents = [near(t(r.bounds.x - self.area.x)), near(t(self.area.right() - r.bounds.right()))];
                    let height = r#"w:line="20" w:lineRule="exact""#.to_owned();
                    (indents, "left", String::new(), height, String::new())
                }
            };
            if !borders.is_empty() {
                borders = format!("<w:pBdr>{borders}</w:pBdr>");
            }
            let _ = write!(
                out,
                r#"<w:p><w:pPr><w:pStyle w:val="{kind}"/>{borders}{tabs}{bidi}<w:spacing w:before="{}" w:after="{}" {height}/><w:ind w:left="{}" w:right="{}" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>{}{runs}</w:p>"#,
                t(before),
                t(after),
                indents[0],
                indents[1],
                std::mem::take(&mut drawn),
            );
            i += 1;
        }
        if self.strips.is_empty() {
            let _ = write!(out, r#"<w:p><w:pPr><w:pStyle w:val="{kind}"/></w:pPr>{drawn}</w:p>"#);
        }
        out
    }
}
