//! The empty grid lines at the foot of each column that should be full,
//! and the places in it that could take them.
use super::{Boxes, Policy};
use crate::{
    layout::flow::{BTreeMap, Content, Cut, Geometry, Item, Pagination, Slice, balance::Adjustable},
    vdt::{GeneratedKind, Role},
};
use std::ops::RangeInclusive;

mod ends;
use ends::{Break, forced, leaves, left};

const EPS: f64 = 0.01;

/// Where an adjustment goes: an item, and how many pieces of it stand before
/// the one that is lowered. It follows the piece when the text above moves.
/// A picture that grows is addressed as piece [`GROWN`].
pub(super) type Key = (usize, u32);

pub(super) const GROWN: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Heading(u8),
    List,
    Display,
    /// Under a float, and the float itself when it covers more columns.
    Float(Option<Wide>),
    /// A box that ends the column, and the room under it.
    Box(f64),
    Loose,
    /// A picture with a safe area, and the lines that it can still take.
    Picture(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wide {
    pub slice: usize,
    pub under: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    pub key: Key,
    pub kind: Kind,
    pub item: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Gap {
    pub page: usize,
    pub column: usize,
    /// The measure of a part page.
    pub measure: Option<f64>,
    pub lines: usize,
    pub candidates: Vec<Candidate>,
}

type Shape = BTreeMap<(usize, usize, usize), Vec<(usize, bool)>>;

/// Pages between two forced breaks. No line moves across either.
#[derive(Clone, Debug)]
pub(super) struct Segment {
    pub pages: RangeInclusive<usize>,
    /// The last page with text. Only objects that wait stand after it.
    pub text: usize,
    pub gaps: Vec<Gap>,
    pub shape: Shape,
    pub rounds: usize,
    pub done: bool,
}

impl Segment {
    pub fn empty(&self) -> usize {
        self.gaps.iter().map(|g| g.lines).sum()
    }
    /// Whether both hold the same pages of text, with no more pages after them.
    pub fn stands(&self, next: &Self) -> bool {
        self.pages.start() == next.pages.start() && self.text == next.text && next.pages.end() <= self.pages.end()
    }
    pub fn box_room(&self) -> f64 {
        let rooms = self.gaps.iter().flat_map(|g| &g.candidates);
        rooms.filter_map(|c| if let Kind::Box(px) = c.kind { Some(px) } else { None }).sum()
    }
    pub fn settled(&self) -> bool {
        self.empty() == 0 && self.box_room() <= super::BOX_EPS
    }
    /// The boxes that take the room below them, among sorted `keys`.
    pub fn frames(&self, keys: &[Key]) -> Vec<Key> {
        let boxes = self.gaps.iter().flat_map(|g| &g.candidates).filter(|c| matches!(c.kind, Kind::Box(_)));
        let mut found: Vec<Key> = boxes.map(|c| c.key).filter(|k| keys.binary_search(k).is_ok()).collect();
        found.sort_unstable();
        found.dedup();
        found
    }
    /// The first page and column that hold other content in `next`.
    pub fn divergence(&self, next: &[Self]) -> Option<(usize, usize)> {
        self.shape
            .iter()
            .find(|(place, blocks)| {
                next.iter().find(|s| s.pages.contains(&place.0)).and_then(|s| s.shape.get(place)) != Some(blocks)
            })
            .map(|(place, _)| (place.0, place.2))
    }
}

struct Column<'a> {
    band: usize,
    index: usize,
    slices: Vec<&'a Slice>,
    // The title across the page stays in the first column. One that opens
    // the page is out of sight there.
    anchor: bool,
    titled: bool,
    used: f64,
}

impl Column<'_> {
    fn tail(&self) -> &Slice {
        self.slices[self.slices.len() - 1]
    }
}

fn hidden(item: &Item) -> bool {
    item.style.hidden || matches!(item.content, Content::HeadingAnchor(_))
}

pub(super) fn collect(plan: &Geometry<'_>, policy: &Policy, items: &[Item], placed: &Pagination) -> Vec<Segment> {
    let body: Vec<&Slice> = placed.slices.iter().filter(|s| !s.floating).collect();
    let mut out = vec![];
    let mut open = Segment { pages: 0..=0, text: 0, gaps: vec![], shape: Shape::new(), rounds: 0, done: false };
    let mut first = 0;
    let adjustable = Adjustable::read(plan.styles);
    let mut start = 0;
    while start < body.len() {
        let page = body[start].page;
        let end = start + body[start..].partition_point(|s| s.page == page);
        let more = end < body.len();
        let flows = more
            && forced(body[end - 1], body[end], items) != Break::Page
            && !left(body[end], items)
            && !leaves(
                plan,
                placed,
                body[start..end].iter().filter(|s| placed.opens(s)).count(),
                body[end],
                items,
                page,
            );
        let sheet = Sheet { plan, policy, items, placed, page, flows, adjustable };
        sheet.read(&body[start..end], body.get(end).copied(), &mut open);
        if !flows {
            open.pages = first..=page;
            open.text = page;
            first = page + 1;
            out.push(std::mem::replace(
                &mut open,
                Segment { pages: 0..=0, text: 0, gaps: vec![], shape: Shape::new(), rounds: 0, done: false },
            ));
        }
        start = end;
    }
    let at_float = placed.slices.partition_point(|s| s.page < first);
    if let Some(last) = out.last_mut()
        && at_float < placed.slices.len()
    {
        last.pages = *last.pages.start()..=placed.slices[placed.slices.len() - 1].page;
    }
    for s in &mut out {
        s.done = s.settled();
    }
    out
}

struct Sheet<'a> {
    plan: &'a Geometry<'a>,
    policy: &'a Policy,
    items: &'a [Item],
    placed: &'a Pagination,
    page: usize,
    flows: bool,
    adjustable: Adjustable,
}

impl Sheet<'_> {
    fn read(&self, body: &[&Slice], next: Option<&Slice>, out: &mut Segment) {
        let page = self.page;
        let columns = self.columns(body);
        let first = self.placed.slices.partition_point(|s| s.page < page);
        let floats = || {
            self.placed.slices[first..]
                .iter()
                .enumerate()
                .take_while(|(_, s)| s.page == page)
                .filter(|(_, s)| s.floating || self.at_cut(s))
        };
        for c in &columns {
            out.shape.insert((page, c.band, c.index), c.slices.iter().map(|s| (s.item, s.lines.start > 0)).collect());
        }
        for (_, f) in floats() {
            out.shape.entry((page, usize::MAX, f.column)).or_default().push((f.item, false));
        }
        // Another run sets the pages past the last one of this.
        if page >= self.plan.joint.until {
            return;
        }
        let styles = self.plan.styles;
        let part = self.placed.parts.get(&page).map(|(_, sheet)| sheet.as_ref());
        let style = part.unwrap_or(&styles.page);
        let grid = styles.body.text.leading;
        let depth = style.writing.depth(style.content_area(0));
        let across = |sheet: &crate::PageStyle| sheet.writing.measure(sheet.content_area(0));
        let count = if part.is_some() { 1 } else { style.frames(0, styles.body.rtl).len() };
        let dropped = styles.settings["footnotes"]["chapterEndAlign"] != "text";
        let last_band = body.iter().filter(|s| self.placed.opens(s)).count();
        for (at, c) in columns.iter().enumerate() {
            let last = at + 1 == columns.len();
            let (top, free) = self.placed.space.area(page as u32, c.index as u32, depth);
            let foot = top + free;
            // A closing cut at the foot of a column takes nothing from it.
            let cuts = |cut: &&Cut| !cut.after_layout && (cut.for_box || cut.depth < foot - 0.01);
            let cut = self.placed.caps.get(&(page, c.band)).filter(cuts);
            // A band cut level over a box that goes to the next page is a
            // closing band, though its text goes on there.
            let closing = !self.flows || cut.is_some_and(|cut| cut.closing);
            let closes = last && !self.flows && cut.is_none_or(|cut| cut.for_box);
            let beside = |used: &dyn Fn(&Column<'_>) -> f64| {
                columns.iter().filter(|k| k.band == c.band && k.index != c.index).map(used).reduce(f64::max)
            };
            let noted = dropped && matches!(self.items[c.tail().item].role, Role::Note(_));
            let limit = match cut {
                // Notes after the text go down to the foot of the page.
                Some(_) if noted => foot,
                Some(cut) => cut.depth.min(foot),
                // The band ends where the next one starts, under a figure
                // too that fills a column by itself.
                None if c.band < last_band => {
                    let next = body.iter().filter(|s| self.placed.opens(s)).nth(c.band);
                    let foot_of = |s: &&Slice| self.placed.opened(s).map_or(s.y - s.before, |b| b.bottom);
                    let next = next.map_or(0., foot_of);
                    next.min(foot).max(c.used)
                }
                None => foot,
            };
            if closes {
                if let Some(px) = self.closing_box(c, limit, beside(&|k| self.last_line(k)), grid) {
                    let item = c.tail().item;
                    let candidates = vec![Candidate { key: (item, self.piece(c.tail())), kind: Kind::Box(px), item }];
                    out.gaps.push(Gap { page, column: c.index, measure: part.map(across), lines: 0, candidates });
                }
                continue;
            }
            let after = body.iter().find(|s| s.item > c.tail().item && !s.wide).copied();
            let after = if last { next } else { after };
            if after.is_some_and(|n| forced(c.tail(), n, self.items) == Break::Column) {
                continue;
            }
            // The tail of a list keeps its margin and its grid line below
            // it. A line that fits there is empty all the same.
            let mut spare = limit - c.used;
            if matches!(self.items[c.tail().item].role, Role::ListItem(_)) {
                spare = spare.max(limit - self.ink(c));
            }
            // So does a list that ends a box, down to the foot of the box
            // and its margin.
            if let Content::Inset(frame) = &self.placed.shown(self.items, c.tail()).content
                && let Some(room) = frame.under_list(c.tail().lines.clone())
            {
                spare = spare.max(limit - self.ink(c) + room);
            }
            if (cut.is_some() || !self.flows)
                && let Some(level) = beside(&|k| k.used)
            {
                // Such a band ends with its tallest column.
                spare = spare.max(limit - c.used).min((level - c.used).max(0.));
            }
            // What the notes leave above them is not always room under the cut.
            if noted && cut.is_some_and(|cut| c.used + ((spare + EPS) / grid).floor() * grid > cut.depth + EPS) {
                continue;
            }
            // Its lines are broken for the place where they stand.
            if self.placed.space.shaped.contains(&(page as u32, c.band, c.index as u32)) {
                continue;
            }
            let mut gap = Gap {
                page,
                column: c.index,
                measure: part.map(across),
                lines: ((spare + EPS) / grid).floor().max(0.) as usize,
                candidates: vec![],
            };
            let floats = floats().collect::<Vec<_>>();
            let over = self.over(c, top, body, &floats);
            self.last_box(c, limit, (over.is_some(), grid), count > 1, closing, &mut gap);
            if gap.lines == 0 && gap.candidates.is_empty() {
                continue;
            }
            let page_floats = floats.iter().map(|f| f.1);
            self.pictures(c, page_floats, (top, foot), closing, &mut gap);
            self.places(c, over.as_deref(), first, closing, &mut gap);
            out.gaps.push(gap);
        }
    }

    fn columns<'s>(&self, body: &[&'s Slice]) -> Vec<Column<'s>> {
        let mut out: Vec<Column<'s>> = vec![];
        let mut band = 0;
        let mut anchor = false;
        let mut titled = false;
        for &s in body {
            if s.wide {
                band += 1;
                anchor = matches!(self.items[s.item].content, Content::Designed(_));
                titled = anchor && s.y > EPS;
                continue;
            }
            if self.placed.opened(s).is_some() {
                band += 1;
                (anchor, titled) = (false, false);
            }
            if out.last().is_none_or(|c| (c.band, c.index) != (band, s.column)) {
                let first = s.column == 0;
                out.push(Column {
                    band,
                    index: s.column,
                    slices: vec![],
                    anchor: anchor && first,
                    titled: titled && first,
                    used: 0.,
                });
            }
            if let Some(c) = out.last_mut() {
                c.slices.push(s);
            }
        }
        for c in &mut out {
            let tail = c.tail();
            let refund = self.placed.heading_space.get(&(self.page, c.band, c.index)).copied().unwrap_or(0.);
            c.used = tail.y + tail.depth + self.placed.gap(tail) + refund;
        }
        out
    }

    /// A box at one side of its column, for lines to run beside. The text
    /// takes it for no block of its own.
    fn beside_text(&self, s: &Slice) -> bool {
        let item = self.placed.shown(self.items, s);
        matches!(item.content, Content::Inset(_)) && item.wrap().is_some()
    }

    /// The foot of the last line, or of the frame that closes the column.
    fn ink(&self, c: &Column<'_>) -> f64 {
        let s = c.tail();
        let item = self.placed.shown(self.items, s);
        match &item.content {
            Content::Text { .. } => s.y + s.lines.len() as f64 * item.height(),
            Content::Inset(frame) => s.y + frame.depth(s.lines.clone()),
            _ => s.y + s.depth,
        }
    }

    /// The foot of the last line of a column, also when a box holds it.
    fn last_line(&self, c: &Column<'_>) -> f64 {
        let s = c.tail();
        match &self.placed.shown(self.items, s).content {
            Content::Inset(frame) => self.ink(c) - frame.under_text(s.lines.clone()),
            _ => self.ink(c),
        }
    }

    /// Whether nothing in sight stands above the last item of the column.
    fn alone(&self, c: &Column<'_>) -> bool {
        !c.titled && c.slices[..c.slices.len() - 1].iter().all(|s| hidden(&self.items[s.item]))
    }

    /// The last column of a section ends where its text ends. A box there
    /// still settles level with the last line beside it, if that is less
    /// than a line away.
    fn closing_box(&self, c: &Column<'_>, limit: f64, level: Option<f64>, grid: f64) -> Option<f64> {
        let s = c.tail();
        if self.policy.boxes == Boxes::Off
            || !matches!(self.items[s.item].content, Content::Inset(_))
            || self.beside_text(s)
            || self.alone(c)
            || s.lines.start > 0
        {
            return None;
        }
        let foot = self.ink(c);
        let px = fraction((level? - foot).min(limit - foot), grid);
        (px > grid * 0.1).then_some(px)
    }

    fn last_box(
        &self,
        c: &Column<'_>,
        limit: f64,
        (under, grid): (bool, f64),
        beside: bool,
        closing: bool,
        gap: &mut Gap,
    ) {
        let s = c.tail();
        if !matches!(self.items[s.item].content, Content::Inset(_)) || self.beside_text(s) {
            return;
        }
        let opens = self.alone(c);
        if opens && (c.anchor || !under || closing) {
            return;
        }
        let part = s.lines.start > 0;
        let foot = if part { limit } else { ((limit + EPS) / grid).floor() * grid };
        let mut px = foot - self.ink(c);
        if closing && !opens && !part {
            px = fraction(px, grid);
            gap.lines = 0;
        }
        if px > grid * 0.1 && beside {
            if self.policy.boxes != Boxes::Off {
                gap.candidates.push(Candidate { key: (s.item, self.piece(s)), kind: Kind::Box(px), item: s.item });
            }
            gap.lines = gap.lines.max((px / grid + EPS).floor() as usize);
        }
    }

    /// Pictures of this column alone that can grow into it: those at its
    /// head or its foot, then those in its text. The heads of a closing band
    /// stay level.
    fn pictures<'s>(
        &self,
        c: &Column<'s>,
        floats: impl Iterator<Item = &'s Slice>,
        (head, foot): (f64, f64),
        closing: bool,
        gap: &mut Gap,
    ) {
        let grid = self.plan.styles.body.text.leading;
        let own = |s: &&Slice| {
            s.floating && s.column == c.index && (s.y >= foot - 0.5 || !closing && s.y + s.depth <= head + 0.5)
        };
        for s in floats.filter(own).chain(c.slices.iter().copied()) {
            if s.wide || self.placed.fitted.contains_key(&s.item) {
                continue;
            }
            let Content::Display(d) = &self.items[s.item].content else { continue };
            if d.columns != 1 {
                continue;
            }
            if let Some(rows) = d.picture_fit.as_ref().and_then(|fit| fit.spare(d, grid)) {
                gap.candidates.push(Candidate { key: (s.item, GROWN), kind: Kind::Picture(rows), item: s.item });
            }
        }
    }

    fn places(&self, c: &Column<'_>, over: Option<&[(usize, &Slice)]>, first: usize, closing: bool, gap: &mut Gap) {
        let mut visible = c.titled;
        for (i, s) in c.slices.iter().enumerate() {
            let item = &self.items[s.item];
            if hidden(item) || self.beside_text(s) || item.style.span && matches!(item.content, Content::Designed(_)) {
                continue;
            }
            let opens = !std::mem::replace(&mut visible, true);
            if matches!(item.content, Content::Inset(_)) {
                continue;
            }
            let leads = i == 0 && !c.anchor;
            let under = leads && over.is_some();
            let mut add = |key, kind| {
                gap.candidates.push(Candidate { key, kind, item: s.item });
            };
            let fresh = s.lines.start == 0;
            // The rows of a contents keep their own rhythm. Its numbered
            // rows are items of a list for what follows them.
            let row = |item: &'_ Item| match &item.content {
                Content::Text { generated: Some(g), .. } => match &g.kind {
                    GeneratedKind::Contents(e) => Some(e.level > 0 && !e.number.is_empty()),
                    _ => None,
                },
                _ => None,
            };
            let listed = |item: &Item| matches!(item.role, Role::ListItem(_)) || row(item) == Some(true);
            let prev = c.slices[..i].iter().rfind(|p| !self.beside_text(p)).map(|p| &self.items[p.item]);
            let heading = if let Role::Heading(n) = item.role { Some(n) } else { None };
            if let Some(level) = heading
                && (!leads && !(opens && closing) || under && !closing)
                && i + 1 < c.slices.len()
            {
                add((s.item, self.piece(s)), Kind::Heading(level));
            } else if under
                && !closing
                && let Some(floats) = over.filter(|floats| self.lowered(floats, s))
            {
                add((s.item, self.piece(s)), Kind::Float(self.wide(c, first, floats)));
            } else if heading.is_none()
                && fresh
                && let Some(prev) = prev
            {
                let display =
                    matches!(prev.role, Role::Formula | Role::Score) || matches!(prev.content, Content::Inset(_));
                if listed(prev) && !listed(item) && row(item).is_none() {
                    // A formula keeps its margin and takes the line all the
                    // same. The next round finds it still empty.
                    add((s.item, 0), Kind::List);
                } else if display && !matches!(item.role, Role::Score | Role::Formula) {
                    add((s.item, 0), Kind::Display);
                }
            }
            if self.policy.loose > 0
                && (matches!(item.role, Role::Paragraph | Role::Note(_)) || item.citation().is_some())
                && s.lines == (0..item.lines())
                && item.lines() >= 2
                && !item.style.span
                && self.adjustable.takes(&item.style)
                && (item.closing_text().is_some() || matches!(&item.content, Content::Text { generated: None, .. }))
            {
                add((s.item, 0), Kind::Loose);
            }
        }
    }

    /// How many pieces of its item the text holds before `s`.
    fn piece(&self, s: &Slice) -> u32 {
        self.placed.before(s)
    }

    /// A figure across the page at the cut above a box.
    fn at_cut(&self, s: &Slice) -> bool {
        s.wide && !s.floating && self.items[s.item].floats().is_some()
    }

    /// The floats that can stand over the column, when it starts below
    /// objects. In a band after the first they stand under the box that
    /// ends the band before. A title across the page hides none.
    fn over<'s>(
        &self,
        c: &Column<'_>,
        top: f64,
        body: &[&'s Slice],
        floats: &[(usize, &'s Slice)],
    ) -> Option<Vec<(usize, &'s Slice)>> {
        if c.band == 0 {
            return (top > 0.).then(|| floats.to_vec());
        }
        let wide = body.iter().filter(|s| self.placed.opens(s)).take(c.band);
        let opens = |s: &Slice| matches!(self.items[s.item].content, Content::Designed(_) | Content::HeadingAnchor(_));
        let boxed = wide.filter(|s| !self.at_cut(s) && !opens(s)).last();
        let (from, head) = (boxed.map_or(0., |s| s.y + s.depth), c.slices[0].y);
        let stands = |s: &Slice| {
            let across = self.items[s.item].floats().map_or(1, |(_, n)| n);
            let over = s.wide || (s.column..s.column + across).contains(&c.index);
            over && s.y >= from - 0.5 && s.y + s.depth <= head + 0.5
        };
        let found = floats.iter().copied().filter(|(_, s)| stands(s)).collect::<Vec<_>>();
        (!found.is_empty()).then_some(found)
    }

    /// A float of the queue heads the column. Under a box at page
    /// coordinates the text keeps its place.
    fn lowered(&self, floats: &[(usize, &Slice)], first: &Slice) -> bool {
        let pinned = &self.placed.space.pinned;
        pinned.is_empty() || floats.iter().any(|(_, f)| !pinned.contains_key(&f.item) && f.y + f.depth <= first.y + 0.5)
    }

    /// The lowest float over this column that also stands over another one.
    fn wide(&self, c: &Column<'_>, first: usize, floats: &[(usize, &Slice)]) -> Option<Wide> {
        let count = self.plan.styles.page.frames(0, self.plan.styles.body.rtl).len();
        let head = c.slices[0].y;
        floats
            .iter()
            .filter_map(|&(i, f)| {
                let (_, across) = self.items[f.item].floats()?;
                let span = if f.wide { 0..count } else { f.column..(f.column + across.max(1)).min(count) };
                (span.len() > 1 && span.contains(&c.index) && f.y + f.depth <= head + 0.5)
                    .then(|| (f.y + f.depth, Wide { slice: first + i, under: span.len() }))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, w)| w)
    }
}

/// What is left of a distance after its whole lines.
fn fraction(px: f64, grid: f64) -> f64 {
    px - (px / grid + EPS).floor() * grid
}
