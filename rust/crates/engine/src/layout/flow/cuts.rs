//! Where a band of columns ends. A box across the page, a title or the end
//! of a section closes it, and its columns should then end at one height.
//! The flow goes back to the start of the band and sets it again under a
//! common cut, one line lower each time the text does not hold.
use super::{
    Content, Cut, FIT_EPS, Flow, FlowCursor, Geometry, Item, Pagination, Slice, UnderOpener,
    balance::{pitched, protects, shared_pitch, tries},
    floats, panels,
};
use crate::layout::inset::Cursor;
use std::collections::BTreeMap;

/// Where the first block of a band resumes.
#[derive(Clone, Copy, Default)]
pub(super) enum Row {
    #[default]
    First,
    Line(usize),
    Part(Cursor),
}

/// What closes a band.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum End {
    /// The flow stops: a section ends here.
    Stop,
    /// A title across the page.
    Title,
    /// A box across the page.
    Box,
    /// A box of one column that leaves the last one for the next page.
    Exit(panels::Exit),
}

pub(super) enum Verdict {
    /// The band stands. What closes it goes under it.
    Stands,
    /// The box does not fit under the band. It opens the next page.
    Leaves,
    /// Set the band again from its start.
    Again,
}

/// The flow where a band begins.
struct Start {
    item: usize,
    row: Row,
    cursor: FlowCursor,
    top: f64,
    under_opener: Option<UnderOpener>,
    opener_snaps: bool,
    opener_above: bool,
    reentered: bool,
    deferred: bool,
    parted: Option<(usize, usize)>,
    /// How low a cut may stand, before the band holds anything.
    base: f64,
    live: floats::Mark,
    out: Mark,
}

/// The lengths of a pagination, and what it already held for the open page.
struct Mark {
    slices: usize,
    blanks: usize,
    blank_end: usize,
    requested: usize,
    numbers: BTreeMap<usize, super::Numbering>,
}

struct Search {
    /// Where the lines are counted from.
    from: f64,
    /// Height of each of them.
    pitch: f64,
    lines: usize,
    left: u32,
    /// It moved down at least once.
    lowered: bool,
    /// No column goes lower.
    floor: f64,
    natural: f64,
    /// Objects of the page before it was cut.
    homes: Vec<usize>,
    /// The cut makes room for the box on this page.
    span: bool,
    /// A cut that held, while a higher one is tried.
    held: Option<usize>,
    /// The cut held before, or comes from the layout being improved.
    sure: bool,
    given: Option<Cut>,
    /// The box that asked for it by going to the next page.
    exit: Option<usize>,
}

/// The open band and the search for its cut.
#[derive(Default)]
pub(super) struct Cutting {
    key: Option<(usize, usize)>,
    start: Option<Box<Start>>,
    search: Option<Search>,
    /// Depth from the head of the page that the columns may not pass.
    pub cut: Option<f64>,
    /// Nothing else is tried for this band.
    pub settled: bool,
    /// The cut in force has not been tried yet.
    fresh: bool,
}

impl Cutting {
    /// A band whose start was not kept.
    pub fn unknown(key: (usize, usize)) -> Self {
        Self { key: Some(key), ..Self::default() }
    }

    /// The cut under trial levels the band of a section that ends there.
    pub fn closes(&self) -> bool {
        self.search.as_ref().is_some_and(|s| s.given.map_or(!s.span, |cut| cut.closing))
    }
}

/// The columns of the open band as the text left them, from the head of
/// the page.
struct Edges {
    tops: Vec<f64>,
    bottoms: Vec<f64>,
    /// The same without the space that belongs to no line or box.
    ink: Vec<f64>,
    filled: Vec<bool>,
    /// Where the page ends in each column.
    floors: Vec<f64>,
    /// The part of each foot that holds notes.
    notes: Vec<f64>,
}

/// Where a figure across the page can stand under the open band.
pub(super) struct Foot {
    pub foot: f64,
    /// Where the page ends for it.
    pub floor: f64,
    /// The band holds text.
    pub text: bool,
}

impl Edges {
    fn low(&self) -> f64 {
        self.bottoms.iter().copied().fold(0., f64::max)
    }
    fn spread(&self) -> f64 {
        self.low() - self.bottoms.iter().copied().fold(f64::INFINITY, f64::min)
    }
    fn top(&self) -> f64 {
        self.tops.iter().copied().fold(f64::INFINITY, f64::min)
    }
    fn floor(&self) -> f64 {
        self.floors.iter().copied().fold(f64::INFINITY, f64::min)
    }
    fn open(&self, cut: f64) -> impl Iterator<Item = usize> {
        (0..self.tops.len()).filter(move |&c| self.floors[c].min(cut) - self.tops[c] > 0.5)
    }
}

fn ink(out: &Pagination, item: &Item, s: &Slice) -> f64 {
    match &item.content {
        Content::Inset(frame) => out.stream(s).map_or_else(|| frame.depth(s.lines.clone()), |span| frame.depth(*span)),
        Content::Text { paragraph, .. } if item.style.band.is_none() => {
            paragraph.lines.get(s.lines.clone()).map_or(s.depth, |v| v.iter().map(|l| l.height).sum())
        }
        _ => s.depth.min(item.height()),
    }
}

impl Pagination {
    fn mark(&self, page: usize) -> Mark {
        Mark {
            slices: self.slices.len(),
            blanks: self.blanks.len(),
            blank_end: self.blanks.last().map_or(0, |b| b.pages.end),
            requested: self.requested_pages,
            numbers: self.numbers.range(page..).map(|(k, v)| (*k, *v)).collect(),
        }
    }

    /// Forget what was placed since `mark`, taken where `item` was next.
    fn back(&mut self, mark: &Mark, (page, band): (usize, usize), item: usize, row: Row) {
        self.slices.truncate(mark.slices);
        self.fitted.split_off(&item);
        self.callout_excess.split_off(&item);
        let line = match row {
            Row::First => 0,
            Row::Line(n) => n,
            Row::Part(at) => at.row,
        };
        self.streams.split_off(&(item, line));
        self.pieces.split_off(&(item, line));
        self.caps.split_off(&(page, band));
        self.boundaries.split_off(&(page, band));
        self.heading_space.split_off(&(page, band, 0));
        let gaps = self.gaps.split_off(&(page, 0, 0));
        self.gaps.extend(gaps.into_iter().take_while(|(k, _)| k.0 == page).filter(|(k, _)| k.2 < item));
        self.numbers.split_off(&page);
        self.numbers.extend(mark.numbers.iter().map(|(k, v)| (*k, *v)));
        self.blanks.truncate(mark.blanks);
        if let Some(last) = self.blanks.last_mut() {
            last.pages.end = mark.blank_end;
        }
        self.requested_pages = mark.requested;
    }
}

impl Flow {
    /// The text is about to enter `item`. If that opens a band, remember
    /// how to come back to it.
    pub(super) fn open_band(
        &mut self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        (item, row): (usize, Row),
        out: &Pagination,
    ) {
        let key = (self.cursor.page_index as usize, self.band);
        if !self.replays || self.cutting.key == Some(key) {
            return;
        }
        let begins = self.cursor.col_index == 0 && (self.cursor.blocks_in_col == 0 || self.top > 0.);
        self.cutting = Cutting { key: Some(key), ..Cutting::default() };
        if !begins || out.parts.contains_key(&key.0) {
            return;
        }
        self.cutting.start = Some(Box::new(Start {
            item,
            row,
            cursor: self.cursor,
            top: self.top,
            under_opener: self.under_opener,
            opener_snaps: self.opener_snaps,
            opener_above: self.opener_above,
            reentered: self.reentered,
            deferred: self.deferred_cap,
            parted: self.parted,
            base: self.base(plan),
            live: self.live.mark(seats),
            out: out.mark(key.0),
        }));
        if let Some(caps) = &plan.levers.caps {
            // A balancing round keeps the cuts of the layout it improves.
            self.cutting.settled = true;
            if let Some(&cut) = caps.get(&key) {
                self.cutting.cut = (!cut.after_layout).then_some(cut.depth);
                self.cutting.search = Some(Search {
                    from: cut.depth,
                    pitch: 0.,
                    lines: 0,
                    left: 0,
                    lowered: false,
                    floor: f64::INFINITY,
                    natural: cut.natural,
                    homes: vec![],
                    span: false,
                    held: None,
                    sure: true,
                    given: Some(cut),
                    exit: cut.exit,
                });
            }
        }
    }

    /// The text left the page of a band that is being cut.
    pub(super) fn escaped(&self) -> bool {
        self.cutting.search.is_some()
            && self.cutting.key.is_some_and(|(page, _)| page != self.cursor.page_index as usize)
    }

    /// Set the open band again: a line lower, at a cut that held, or whole.
    pub(super) fn retry(&mut self, out: &mut Pagination) -> (usize, Row) {
        let next = self.cutting.search.take().and_then(|mut s| {
            if let Some(lines) = s.held.take() {
                (s.lines, s.sure) = (lines, true);
                return Some(s);
            }
            if s.sure || s.left == 0 || s.from + (s.lines + 1) as f64 * s.pitch > s.floor + 0.5 {
                return None;
            }
            (s.lines, s.left, s.lowered) = (s.lines + 1, s.left - 1, true);
            Some(s)
        });
        self.cutting.settled = true;
        self.cutting.cut = next.as_ref().map(|s| s.from + s.lines as f64 * s.pitch);
        self.cutting.search = next;
        self.again(out)
    }

    fn again(&mut self, out: &mut Pagination) -> (usize, Row) {
        let key = self.cutting.key.expect("an open band");
        let at = self.cutting.start.as_ref().expect("the start of the band");
        self.cursor = at.cursor;
        self.top = at.top;
        self.band = key.1;
        self.under_opener = at.under_opener;
        self.opener_snaps = at.opener_snaps;
        self.opener_above = at.opener_above;
        self.reentered = at.reentered;
        self.deferred_cap = at.deferred;
        self.parted = at.parted;
        self.live.back(&at.live);
        out.back(&at.out, key, at.item, at.row);
        (at.item, at.row)
    }

    fn edges(&self, plan: &Geometry<'_>, items: &[Item], out: &Pagination, columns: usize) -> Edges {
        let page = self.cursor.page_index;
        let style = &plan.styles.page;
        let height = style.writing.depth(style.content_area(page as usize));
        let group = self.group(page);
        let tops = (0..columns as u32).map(|c| self.top + group.top(page, c)).collect::<Vec<_>>();
        let floors = (0..columns as u32).map(|c| height - group.foot(page, c)).collect();
        let notes = (0..columns as u32).map(|c| group.notes(page, c)).collect();
        let mut e =
            Edges { bottoms: tops.clone(), ink: tops.clone(), filled: vec![false; columns], tops, floors, notes };
        if self.opener_above && self.cursor.col_index == 0 && self.cursor.blocks_in_col > 0 {
            e.bottoms[0] = e.bottoms[0].max(self.top + self.cursor.used_height);
        }
        for s in out.slices.iter().rev().take_while(|s| s.page == page as usize && !s.wide) {
            let c = s.column;
            e.bottoms[c] = e.bottoms[c].max(s.y + s.depth + out.gap(s));
            e.ink[c] = e.ink[c].max(s.y + ink(out, out.shown(items, s), s));
            e.filled[c] = true;
        }
        e
    }

    /// How low the page lets a cut stand. A note takes only its own column.
    fn base(&self, plan: &Geometry<'_>) -> f64 {
        let page = self.cursor.page_index;
        let style = &plan.styles.page;
        let height = style.writing.depth(style.content_area(page as usize));
        let group = self.group(page);
        let columns = 0..style.frames(page as usize, plan.styles.body.rtl).len() as u32;
        columns.map(|c| height - group.foot(page, c) + group.notes(page, c)).fold(f64::INFINITY, f64::min)
    }

    /// The foot of the open band before the box `index`, for a figure across
    /// the page. None unless the band is level, or `cut` for the box.
    pub(super) fn foot_of_band(
        &self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        items: &[Item],
        index: usize,
        cut: bool,
        out: &Pagination,
    ) -> Option<Foot> {
        let style = &plan.styles.page;
        let page = self.cursor.page_index as usize;
        let columns = style.frames(page, plan.styles.body.rtl).len();
        if columns < 2 || out.parts.contains_key(&page) || out.fixed.contains_key(&page) {
            return None;
        }
        let e = self.edges(plan, items, out, columns);
        if !cut && e.spread() > 0.5 && !self.beside_figure(seats, &e, index) {
            return None;
        }
        let side = seats.side_foot(page as u32, self.band).unwrap_or(0.);
        let text = e.filled.contains(&true) || self.opener_above && self.cursor.blocks_in_col > 0;
        Some(Foot { foot: e.low().max(side), floor: self.live.floor_across(seats), text })
    }

    /// Whether the text under the cut is set as it would be without one.
    fn holds(&self, seats: &floats::Seats<'_>, items: &[Item], out: &Pagination, e: &Edges, s: &Search) -> bool {
        let cut = self.cutting.cut.unwrap_or(f64::INFINITY);
        if !s.span
            && (self.live.outcome(seats, &s.homes, e.tops.len() as u32).displaced || e.open(cut).nth(1).is_none())
        {
            return false;
        }
        if e.ink.iter().zip(&e.tops).any(|(ink, top)| *ink > cut.max(*top) + 0.5) {
            return false;
        }
        let page = self.cursor.page_index as usize;
        let here = out.slices.iter().rev().take_while(|s| s.page == page && !s.wide).count();
        out.slices[out.slices.len() - here..].windows(2).all(|pair| {
            pair[0].column == pair[1].column || !protects(&items[pair[0].item], pair[0].item == pair[1].item, true)
        })
    }

    /// The least lines that hold what the columns hold, shared out evenly.
    /// Columns of different widths count by area.
    fn level_lines(&self, plan: &Geometry<'_>, e: &Edges, feet: bool, pitch: f64) -> usize {
        let style = &plan.styles.page;
        let top = e.top();
        let used = e.bottoms.iter().map(|b| b - top);
        // Feet that only some columns have count as text. Notes do not:
        // they stand under the cut.
        let floors = || e.floors.iter().zip(&e.notes).map(|(f, n)| f + n);
        let shared = floors().fold(0., f64::max);
        let extra = if feet { floors().map(|f| shared - f).sum::<f64>() } else { 0. };
        let widths = style
            .frames(self.cursor.page_index as usize, plan.styles.body.rtl)
            .iter()
            .map(|f| style.writing.measure(*f))
            .collect::<Vec<_>>();
        let n = e.bottoms.len() as f64;
        let mean = if widths.len() == e.bottoms.len() && widths.iter().any(|w| (w - widths[0]).abs() > 0.5) {
            used.zip(&widths).map(|(u, w)| u * w).sum::<f64>() / widths.iter().sum::<f64>() + extra / n
        } else {
            (used.sum::<f64>() + extra) / n
        };
        let heads = (0..e.tops.len()).filter(|&c| !e.filled[c] && e.tops[c] > top).map(|c| e.tops[c] - top);
        let head = heads.fold(0., f64::max);
        ((mean.max(head) - 0.01) / pitch).ceil().max(1.) as usize
    }

    /// The band ends before item `index`, which closes it.
    pub(super) fn settle(
        &mut self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        items: &[Item],
        (index, end): (usize, End),
        out: &mut Pagination,
    ) -> Verdict {
        let style = &plan.styles.page;
        let page = self.cursor.page_index;
        let key = (page as usize, self.band);
        let columns = style.frames(key.0, plan.styles.body.rtl).len();
        let grid = plan.styles.body.text.leading;
        if columns < 2 || grid <= 0. || out.parts.contains_key(&key.0) || out.fixed.contains_key(&key.0) {
            return Verdict::Stands;
        }
        if end == End::Stop && (style.balance || self.cutting.search.is_some()) {
            // A forced break may have left the page of the last text.
            self.live.open(seats, page, false, None);
            self.live.end_run(seats, index, None, true, &mut self.cursor);
        }
        let mut e = self.edges(plan, items, out, columns);
        if let End::Exit(last) = end {
            let c = columns - 1;
            (e.bottoms[c], e.ink[c]) = (e.bottoms[c].max(last.foot), e.ink[c].max(last.ink));
        }
        let text = e.filled.contains(&true);
        let item = items.get(index).filter(|_| end == End::Box);
        let tried = self.cutting.key == Some(key) && self.cutting.search.is_some();
        let asker = matches!(end, End::Exit(_)).then_some(index);
        if let Some(s) = self.cutting.search.as_ref().filter(|s| tried && s.exit != asker) {
            // The cut in force is that of another boundary. Either the text
            // leaves it here, or the box that asked for it did not.
            return if asker.is_some() || s.given.is_some() { Verdict::Stands } else { Verdict::Again };
        }
        if let Some(mut s) = self.cutting.search.take().filter(|_| tried) {
            if let Some(cut) = s.given {
                out.caps.insert(key, cut);
            } else {
                // A box that finds room under the cut of a closing band
                // stays there, and so does the text.
                let stays = item.is_some_and(|b| self.takes(plan, b, e.low(), e.floor()));
                s.span |= stays;
                let room = item.is_none() || !s.span || stays;
                // Columns that run beside something keep their own length.
                let shaped = !s.span && self.live.shaped(page, self.band);
                if !room || shaped || !self.holds(seats, items, out, &e, &s) {
                    self.cutting.search = Some(s);
                    return Verdict::Again;
                }
                let cut = self.cutting.cut.expect("a cut");
                if !s.sure && end != End::Box && !s.lowered {
                    // One try at the lines that every column leaves empty.
                    let (mut free, mut n) = (0, 0);
                    for c in e.open(cut) {
                        free += ((cut - e.ink[c] + 0.01) / s.pitch).floor().max(0.) as usize;
                        n += 1;
                    }
                    let slack = free / n.max(1);
                    if slack > 0 && slack < s.lines {
                        s.held = Some(s.lines);
                        s.lines -= slack;
                        s.left = 0;
                        self.cutting.cut = Some(s.from + s.lines as f64 * s.pitch);
                        self.cutting.search = Some(s);
                        self.cutting.fresh = true;
                        return Verdict::Again;
                    }
                }
                out.caps.insert(
                    key,
                    Cut {
                        depth: cut,
                        natural: s.natural,
                        after_layout: false,
                        closing: !s.span,
                        for_box: s.span,
                        exit: s.exit,
                    },
                );
            }
            self.cutting.settled = true;
        }
        let cut = out.caps.contains_key(&key);
        let Some(item) = item else {
            if let End::Exit(last) = end
                && cut
            {
                // The columns stay cut, and the box goes on.
                if last.space > 0. {
                    out.heading_space.insert((key.0, key.1, columns - 1), last.space);
                }
                return Verdict::Leaves;
            }
            if !text && !self.opener_above || cut || self.live.shaped(page, self.band) {
                return Verdict::Stands;
            }
            return self.even(plan, seats, items, &e, (index, end), out);
        };
        if !text {
            return Verdict::Stands;
        }
        // The box needs a level band, or one cut for it. A box that breaks
        // also follows columns a line apart.
        let level = cut || e.spread() <= 0.5 || self.beside_figure(seats, &e, index);
        if level && self.takes(plan, item, e.low(), e.floor())
            || !level && e.spread() <= grid + 0.5 && self.breaks(plan, item, e.low(), e.floor())
        {
            return Verdict::Stands;
        }
        if !cut && !level && !self.cutting.settled && self.cutting.key == Some(key) && self.cutting.start.is_some() {
            let lines = self.level_lines(plan, &e, false, grid);
            if self.takes(plan, item, e.top() + lines as f64 * grid, e.floor()) {
                self.seek(&e, lines, vec![], true, None, (grid, grid));
                return Verdict::Again;
            }
        }
        let before = plan.styles.settings["headings"]["balancing"]["beforeSpan"] != false;
        if before && !cut && matches!(self.even(plan, seats, items, &e, (index, end), out), Verdict::Again) {
            return Verdict::Again;
        }
        Verdict::Leaves
    }

    fn seek(
        &mut self,
        e: &Edges,
        lines: usize,
        homes: Vec<usize>,
        span: bool,
        exit: Option<usize>,
        (pitch, grid): (f64, f64),
    ) {
        let from = e.top();
        self.cutting.cut = Some(from + lines as f64 * pitch);
        self.cutting.fresh = true;
        let (deferred, base) = self.cutting.start.as_ref().map_or((false, e.floor()), |s| (s.deferred, s.base));
        self.cutting.search = Some(Search {
            from,
            lines,
            pitch,
            left: tries(pitch, grid) as u32 - u32::from(deferred),
            lowered: false,
            floor: if span { e.floor() } else { base },
            natural: e.low(),
            homes,
            span,
            held: None,
            sure: false,
            given: None,
            exit,
        });
    }

    /// Cut the band level, as a section leaves it.
    fn even(
        &mut self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        items: &[Item],
        e: &Edges,
        (index, end): (usize, End),
        out: &mut Pagination,
    ) -> Verdict {
        let grid = plan.styles.body.text.leading;
        let key = (self.cursor.page_index as usize, self.band);
        if !plan.styles.page.balance || plan.levers.open || self.parted == Some(key) || out.caps.contains_key(&key) {
            return Verdict::Stands;
        }
        if e.spread() <= grid + 0.5 {
            let depth = ((e.low() - 0.01) / grid).ceil() * grid;
            let height = plan.styles.page.writing.depth(plan.styles.page.content_area(key.0));
            if !matches!(end, End::Title | End::Exit(_)) && depth > 0. && (self.live.crowded() || depth < height - 0.01)
            {
                out.caps.insert(
                    key,
                    Cut { depth, natural: e.low(), after_layout: true, closing: true, for_box: false, exit: None },
                );
            }
            return Verdict::Stands;
        }
        let Some(base) = self.cutting.start.as_ref().map(|s| s.base) else { return Verdict::Stands };
        if self.cutting.settled || self.cutting.key != Some(key) {
            return Verdict::Stands;
        }
        // The lines of an index or a bibliography count by their own leading.
        let first = out.slices.iter().rposition(|s| s.page != key.0 || s.wide).map_or(0, |i| i + 1);
        let slices = || {
            let text = out.slices[first..]
                .iter()
                .filter(|s| !s.floating)
                .map(|s| (out.shown(items, s), s))
                .filter(|(i, _)| pitched(i));
            text.map(|(i, s)| (s.column as u32, s.lines.len(), s.y, i.height()))
        };
        let pitch = shared_pitch(slices, plan.styles, grid);
        let lines = self.level_lines(plan, e, true, pitch);
        if e.open(f64::INFINITY).nth(1).is_none() || e.top() + lines as f64 * pitch > base + 0.5 {
            return Verdict::Stands;
        }
        let mut homes = self.live.here(seats);
        if !matches!(end, End::Exit(_)) {
            homes.extend(self.live.homes(seats, self.cursor));
        }
        self.seek(e, lines, homes, false, matches!(end, End::Exit(_)).then_some(index), (pitch, grid));
        Verdict::Again
    }

    /// Where to go on from after [`Verdict::Again`].
    pub(super) fn restart(&mut self, out: &mut Pagination) -> (usize, Row) {
        if std::mem::take(&mut self.cutting.fresh) { self.again(out) } else { self.retry(out) }
    }

    /// Whether a box fits under a band that ends at `foot`, or a first part
    /// of one that breaks.
    fn takes(&self, plan: &Geometry<'_>, item: &Item, foot: f64, floor: f64) -> bool {
        let spacing = self.cursor.pending_spacing.max(item.style.before);
        self.frame_fits(plan, item, (foot, spacing), floor, plan.styles.body.text.leading)
            || self.crops(plan, item, (foot, spacing), floor)
            || self.breaks(plan, item, foot, floor)
    }

    fn breaks(&self, plan: &Geometry<'_>, item: &Item, foot: f64, floor: f64) -> bool {
        let config = super::run_config(plan);
        let Content::Inset(frame) = &item.content else { return false };
        let at = panels::snap(foot, config.baseline_grid) + self.cursor.pending_spacing.max(item.style.before);
        panels::can_split(item, config)
            && frame.cut(Cursor::default(), floor - at + FIT_EPS, config.col_height).is_some()
    }

    /// The columns with text are level, and the others hold a figure that
    /// the block before the box names. No cut could level them better.
    fn beside_figure(&self, seats: &floats::Seats<'_>, e: &Edges, index: usize) -> bool {
        let text = || (0..e.tops.len()).filter(|&c| e.filled[c]).map(|c| e.bottoms[c]);
        text().fold(0., f64::max) - text().fold(f64::INFINITY, f64::min) <= 0.5
            && (0..e.tops.len())
                .filter(|&c| !e.filled[c])
                .all(|c| e.tops[c] > self.top && self.live.head_named_by(seats, c, index.saturating_sub(1)))
    }
}

/// The band has a page-wide box to give way to.
pub(super) fn replays(items: &[Item], balance: bool) -> bool {
    balance || items.iter().any(super::crosses)
}
