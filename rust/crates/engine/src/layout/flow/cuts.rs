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

mod edges;
mod level;
mod marks;
pub(super) use edges::Edges;

/// Where the first block of a band resumes.
#[derive(Clone, Copy, Default)]
pub(super) enum Row {
    #[default]
    First,
    Line(usize),
    Part(Cursor),
}

/// The item that opens a band, how many pieces of it stand before, and how
/// many bands it opened before this one and left.
pub(super) type Opens = (usize, u32, u32);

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

impl End {
    /// The box that leaves the page.
    fn exit(self) -> Option<usize> {
        if let Self::Exit(box_) = self { Some(box_.item) } else { None }
    }
}

pub(super) enum Verdict {
    /// The band stands. What closes it goes under it.
    Stands,
    /// The box does not fit under the band. It opens the next page.
    Leaves,
    /// Set the band again from its start.
    Again,
}

/// The first cut to try in the band before a section, and its start.
#[derive(Clone, Copy)]
pub(super) struct Asked {
    item: usize,
    piece: u32,
    /// None if its columns were level before they were balanced.
    lines: usize,
    pitch: f64,
}

/// The flow where a band begins.
struct Start {
    item: usize,
    /// How many pieces of the item stand before the band.
    piece: u32,
    visit: u32,
    row: Row,
    cursor: FlowCursor,
    top: f64,
    under_opener: Option<UnderOpener>,
    opener_space: f64,
    opener_snaps: bool,
    opener_above: bool,
    opener_keeps: bool,
    reentered: bool,
    deferred: bool,
    parted: Option<(usize, usize)>,
    /// The space above the item is part of the band. What stood under the
    /// block before it until then.
    spaced: Option<f64>,
    /// How low a cut may stand, before the band holds anything.
    base: f64,
    /// The item had its first turn.
    grounded: bool,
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
    /// The band had room to fill before it was cut.
    short: bool,
    /// The cut in force has not been tried yet.
    fresh: bool,
    /// Text left the page of this band under a cut a line or more higher.
    spilled: bool,
    /// The chapter of the text that opens the band.
    chapter: Option<usize>,
    /// The same of a band before that a box left. That text would start this
    /// one, so this one keeps its first cut.
    pushed: bool,
    /// A closing cut was sought in the chapter.
    pub sought: bool,
}

/// A band that nothing comes back to.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Closed {
    key: Option<(usize, usize)>,
    cut: Option<f64>,
    chapter: Option<usize>,
    flags: [bool; 6],
}

impl From<Closed> for Cutting {
    fn from(Closed { key, cut, chapter, flags }: Closed) -> Self {
        let [settled, short, fresh, spilled, pushed, sought] = flags;
        Self { key, start: None, search: None, cut, chapter, settled, short, fresh, spilled, pushed, sought }
    }
}

impl Cutting {
    pub fn opens(&self) -> Option<Opens> {
        self.start.as_ref().map(|s| (s.item, s.piece, s.visit))
    }

    /// The space above `item` goes into the band that it opens.
    pub fn over_space(&mut self, item: usize, out: &Pagination) {
        if let Some(start) = self.start.as_mut().filter(|s| s.item == item) {
            start.spaced = Some(out.slices.last().map_or(0., |s| out.gap(s)));
        }
    }

    /// Whether `item` opens the band again, its space first.
    pub fn starts_over(&self, item: usize) -> bool {
        self.start.as_ref().is_some_and(|s| s.item == item && s.spaced.is_some())
    }

    /// Whether its band is this one.
    pub fn of(&self, page: usize, band: usize) -> bool {
        self.key.is_none_or(|own| own == (page, band))
    }

    /// The band, once no cut is sought for it.
    pub fn closed(&self) -> Option<Closed> {
        let flags = [self.settled, self.short, self.fresh, self.spilled, self.pushed, self.sought];
        self.search.is_none().then_some(Closed { key: self.key, cut: self.cut, chapter: self.chapter, flags })
    }

    /// A band of the same text whose start was not kept.
    pub fn unknown(&self, key: (usize, usize)) -> Self {
        Self { key: Some(key), chapter: self.chapter, sought: self.sought, ..Self::default() }
    }

    /// The last page is entered again.
    pub fn reentered(&self) -> Self {
        Self { sought: self.sought, ..Self::default() }
    }

    /// The cut under trial levels the band of a section that ends there.
    pub fn closes(&self) -> bool {
        self.search.as_ref().is_some_and(|s| s.given.map_or(!s.span, |cut| cut.closing))
    }
}

/// Where a figure across the page can stand under the open band.
pub(super) struct Foot {
    pub foot: f64,
    /// Where the page ends for it.
    pub floor: f64,
    /// The band holds text.
    pub text: bool,
}

impl Flow {
    /// The text is about to enter `item`. If that opens a band, remember
    /// how to come back to it.
    pub(super) fn open_band(
        &mut self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        (item, row): (usize, Row),
        chapter: usize,
        out: &mut Pagination,
    ) {
        let key = (self.cursor.page_index as usize, self.band);
        if !self.replays || self.cutting.key == Some(key) {
            return;
        }
        let begins = self.cursor.col_index == 0 && (self.cursor.blocks_in_col == 0 || self.top > 0.);
        // The cuts of a chapter owe nothing to the one before it.
        let before = self.cutting.chapter.filter(|&c| c != chapter);
        let pushed = self.cutting.spilled && before.is_none();
        self.cutting = Cutting {
            key: Some(key),
            chapter: Some(chapter),
            pushed,
            sought: self.cutting.sought && before.is_none(),
            ..Cutting::default()
        };
        if !begins || out.parts.contains_key(&key.0) {
            return;
        }
        let piece = out.standing(item);
        let visit = self.opened.filter(|last| (last.0, last.1) == (item, piece)).map_or(0, |last| last.2 + 1);
        self.opened = Some((item, piece, visit));
        self.cutting.start = Some(Box::new(Start {
            item,
            piece,
            visit,
            row,
            cursor: self.cursor,
            top: self.top,
            under_opener: self.under_opener,
            opener_space: self.opener_space,
            opener_snaps: self.opener_snaps,
            opener_above: self.opener_above,
            opener_keeps: self.opener_keeps,
            reentered: self.reentered,
            deferred: self.deferred_cap,
            parted: self.parted,
            spaced: None,
            base: self.base(plan),
            grounded: false,
            live: self.live.mark(seats),
            out: out.mark(key.0),
        }));
        let opens = self.cutting.opens();
        let given = if let Some(caps) = &plan.levers.caps {
            // A balancing round keeps the cuts of the layout it improves.
            self.cutting.settled = true;
            let own = |cut: &&Cut| !cut.after_layout && cut.opens.is_some() && cut.opens == opens;
            // The text can open the band of another page now.
            let given = caps.get(&key).filter(|c| c.after_layout || c.opens.is_none() || own(c));
            given.or_else(|| caps.values().find(own))
        } else {
            // The final search can start this band on a different page.
            opens.and_then(|start| plan.levers.spans.get(&start))
        };
        let base = self.cutting.start.as_ref().map_or(f64::INFINITY, |s| s.base);
        if let Some(&cut) = given.filter(|c| c.after_layout || c.depth <= base + 0.5) {
            self.cutting.settled = true;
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

    /// Item `index` had its turn. If it opens the band, what found its
    /// place first also stops a cut. An object that sends it to another
    /// column does not.
    pub(super) fn ground(&mut self, plan: &Geometry<'_>, index: usize) {
        let base = self.base(plan);
        let first =
            self.cutting.start.as_mut().filter(|s| s.item == index && !s.grounded && self.cutting.search.is_none());
        if let Some(start) = first {
            start.grounded = true;
            start.base = start.base.min(base);
        }
    }

    /// The text left the page of a band that is being cut.
    pub(super) fn escaped(&self) -> bool {
        self.cutting.search.is_some()
            && self.cutting.key.is_some_and(|(page, _)| page != self.cursor.page_index as usize)
    }

    /// Set the open band again: a line lower, at a cut that held, or whole.
    pub(super) fn retry(&mut self, out: &mut Pagination) -> (usize, Row) {
        let escaped = self.escaped();
        let next = self.cutting.search.take().and_then(|mut s| {
            if let Some(lines) = s.held.take() {
                (s.lines, s.sure) = (lines, true);
                self.cutting.spilled = escaped && s.exit.is_some();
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
        self.opener_space = at.opener_space;
        self.opener_snaps = at.opener_snaps;
        self.opener_above = at.opener_above;
        self.opener_keeps = at.opener_keeps;
        self.reentered = at.reentered;
        self.deferred_cap = at.deferred;
        self.parted = at.parted;
        self.live.back(&at.live);
        out.back(&at.out, key, at.item, at.row);
        if let (Some(gap), Some(s)) = (at.spaced, out.slices.last()) {
            out.gaps.insert((s.page, s.column, s.item), gap);
        }
        (at.item, at.row)
    }

    /// The pieces of the open band, last first.
    pub(super) fn open_band_of<'o>(&self, out: &'o Pagination) -> impl Iterator<Item = &'o Slice> {
        let page = self.cursor.page_index as usize;
        // A hidden title leaves nothing across the page to stop at.
        let over = self.band.checked_sub(1).and_then(|band| out.boundaries.get(&(page, band)));
        let head = over.filter(|b| b.hidden.is_some()).map_or(f64::NEG_INFINITY, |b| b.top - 0.02);
        out.slices.iter().rev().take_while(move |s| s.page == page && !s.wide && s.y >= head)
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
    fn holds(
        &self,
        seats: &floats::Seats<'_>,
        items: &[Item],
        out: &Pagination,
        (e, s): (&Edges, &Search),
        index: usize,
    ) -> bool {
        let cut = self.cutting.cut.unwrap_or(f64::INFINITY);
        if !s.span
            && (self.live.outcome(seats, &s.homes, e.tops.len() as u32).displaced || e.open(cut).nth(1).is_none())
        {
            return false;
        }
        if e.ink.iter().zip(&e.tops).any(|(ink, top)| *ink > cut.max(*top) + 0.5) {
            return false;
        }
        // Nor does it change which boxes float.
        if let Some(stays) = seats.stays.filter(|stays| !stays.is_empty()) {
            let page = self.cursor.page_index as usize;
            let text = out.slices.iter().rev().take_while(|s| s.page == page).filter(|s| !s.floating && !s.wide);
            let text = text.map(|s| (&items[s.item], s.page, s.column)).collect::<Vec<_>>();
            if !stays.agree(text.into_iter().rev(), e.tops.len(), items.get(index)) {
                return false;
            }
        }
        // Nor does the cut of a closing band leave a title at the foot of a
        // column that goes on in the next. One made for a box can.
        if s.span {
            return true;
        }
        let shortened = |c: usize| e.floors[c] > cut + 0.01;
        let titled = self.cutting.start.as_ref().is_some_and(|s| s.opener_keeps && s.opener_above && s.top > 0.);
        if titled && shortened(0) && !e.filled[0] && e.filled.contains(&true) {
            return false;
        }
        let mut below: Option<&Slice> = None;
        // A box that text wraps is no part of the text of its column.
        let beside = |s: &Slice| matches!(items[s.item].content, Content::Inset(_)) && items[s.item].wrap().is_some();
        self.open_band_of(out).filter(|s| !s.floating && !beside(s)).all(|s| {
            let next = below.replace(s);
            next.is_none_or(|next| next.column == s.column || !shortened(s.column) || !protects(&items[s.item]))
        })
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
        let asker = end.exit();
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
                if !room || shaped || !self.holds(seats, items, out, (&e, &s), index) {
                    self.cutting.search = Some(s);
                    return Verdict::Again;
                }
                let cut = self.cutting.cut.expect("a cut");
                let tries = !s.sure && end != End::Box && !s.lowered && s.held.is_none();
                if tries && !self.cutting.pushed {
                    // One try at the lines that every column leaves empty.
                    let (mut free, mut n) = (0, 0);
                    let added = self.added(plan, out, columns);
                    for c in e.open(cut) {
                        let foot = cut.min(e.floors[c]);
                        free += ((foot - e.ink[c] + added[c] + 0.01) / s.pitch).floor().max(0.) as usize;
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
                        short: self.cutting.short,
                        opens: self.cutting.opens(),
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
        // A title across the page and the space under it make a band too.
        if !text && !(self.opener_above && self.cursor.blocks_in_col > 0) {
            let balancing = &plan.styles.settings["headings"]["balancing"];
            if self.opener_above
                && !cut
                && balancing["beforeSpan"] != false
                && e.spread() <= 0.5
                && !self.takes(plan, item, e.low(), e.floor())
            {
                // It leaves a band that only holds the title over it.
                _ = self.even(plan, seats, items, &e, (index, end), out);
            }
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
        let from = self.counted(e, pitch, grid);
        self.cutting.cut = Some(from + lines as f64 * pitch);
        self.cutting.fresh = true;
        self.cutting.sought |= !span;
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
        if !plan.styles.page.balance || self.parted == Some(key) || out.caps.contains_key(&key) {
            return Verdict::Stands;
        }
        let ends = end == End::Stop && index > 0;
        if ends
            && (plan.levers.open || plan.levers.idle())
            && let Some(start) = &self.cutting.start
        {
            let pitch = self.band_pitch(plan, items, out);
            let lines = if e.spread() > grid + 0.5 { self.level_lines(plan, e, true, pitch) } else { 0 };
            out.asked.insert(index, Asked { item: start.item, piece: start.piece, lines, pitch });
        }
        if plan.levers.open {
            return Verdict::Stands;
        }
        self.cutting.short |= end == End::Stop && self.short(e, items, out, grid);
        let asked = plan.levers.asked.get(&index).filter(|_| ends);
        let asked =
            asked.filter(|a| self.cutting.start.as_ref().is_some_and(|s| (s.item, s.piece) == (a.item, a.piece)));
        let level = asked.is_some_and(|a| a.lines == 0);
        // On other sheets the chapter can have a cut that is not known here.
        // Nor is it known, but as the first placement asked for it, in a band
        // further on.
        let same = |i: usize| items[i - 1].id.chapter == items[index - 1].id.chapter;
        let ahead = || plan.levers.asked.iter().any(|(&i, a)| a.lines > 0 && i > 0 && same(i));
        let sought = self.cutting.sought || plan.joint.shares || level && ahead();
        let asked = asked.filter(|a| a.lines > 0 || !sought);
        if level && e.spread() > grid + 0.5 && !sought {
            // Only the room that balancing added parts its columns. Another
            // cut in the chapter has them measured with that room.
            return Verdict::Stands;
        }
        // What balancing left level closes when no cut held.
        let tried = self.cutting.settled && plan.levers.caps.is_none();
        if (asked.is_none() || level || tried) && e.spread() <= grid + 0.5 {
            return self.end_level(plan, e, (key, end), out);
        }
        let Some(base) = self.cutting.start.as_ref().map(|s| s.base) else { return Verdict::Stands };
        if self.cutting.settled || self.cutting.key != Some(key) {
            return Verdict::Stands;
        }
        let (lines, pitch) = asked.map_or_else(
            || {
                let pitch = self.band_pitch(plan, items, out);
                (self.level_lines(plan, e, true, pitch), pitch)
            },
            |a| (a.lines, a.pitch),
        );
        if e.open(f64::INFINITY).nth(1).is_none() || self.counted(e, pitch, grid) + lines as f64 * pitch > base + 0.5 {
            // No column reaches down to that cut.
            let level = e.spread() <= grid + 0.5;
            return if level { self.end_level(plan, e, (key, end), out) } else { Verdict::Stands };
        }
        let mut homes = self.live.here(seats);
        if !matches!(end, End::Exit(_)) {
            homes.extend(self.live.homes(seats, self.cursor));
        }
        self.seek(e, lines, homes, false, end.exit(), (pitch, grid));
        Verdict::Again
    }

    /// The columns end level without a cut.
    fn end_level(
        &mut self,
        plan: &Geometry<'_>,
        e: &Edges,
        (key, end): ((usize, usize), End),
        out: &mut Pagination,
    ) -> Verdict {
        if !matches!(end, End::Title | End::Exit(_)) {
            self.close_level(plan, e, key, out);
            if let Some(cut) = out.caps.get(&key).filter(|_| end == End::Stop && self.live.waiting()) {
                // What still waits finds no room over it nor under it.
                self.live.cut_at(Some(cut.depth), true);
            }
        }
        Verdict::Stands
    }

    /// The leading of the open band. The lines of an index or a
    /// bibliography count by their own.
    fn band_pitch(&self, plan: &Geometry<'_>, items: &[Item], out: &Pagination) -> f64 {
        let first = out.slices.len() - self.open_band_of(out).count();
        let slices = || {
            let text = out.slices[first..]
                .iter()
                .filter(|s| !s.floating)
                .map(|s| (out.shown(items, s), s))
                .filter(|(i, _)| pitched(i));
            text.map(|(i, s)| {
                // The rows of a table are one line.
                let lines = if matches!(i.content, Content::Display(_)) { 1 } else { s.lines.len() };
                (s.column as u32, lines, s.y, i.height())
            })
        };
        shared_pitch(slices, plan.styles, plan.styles.body.text.leading)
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
