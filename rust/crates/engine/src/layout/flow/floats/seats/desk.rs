//! The notes of the open page. The lines that first call a note and the
//! note share a column: its foot goes up by the depth of the note as soon as
//! those lines stand in it, and the paginator counts that depth before it
//! accepts them. Nothing that stands already moves for a note.
use super::super::notes::Site;
use super::{ColumnPart, Content, FlowCursor, Item, Live, Seats, Slice};
use crate::Paragraph;
use postext_layout::paginate::note_rows;
use std::collections::VecDeque;

/// Notes without a place yet, by their place in the list of the run.
#[derive(Clone, Default)]
pub(super) struct Desk {
    /// Called in a box. They wait for the text that the flow sets next.
    pending: Vec<(usize, Option<usize>)>,
    /// Called on the first page of a spread. They wait for the second.
    deferred: Vec<usize>,
    /// The page they wait for.
    until: u32,
    /// The rest of notes deeper than their column.
    carry: VecDeque<Rest>,
}

/// What is left of a note, from one of its lines on. It keeps the lines
/// that it has at the width of its first column, or of the part page.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Rest {
    note: usize,
    from: usize,
    width: usize,
}

impl Desk {
    /// The page that notes waited for last, when none waits now.
    pub fn idle(&self) -> Option<u32> {
        let Self { pending, deferred, until, carry } = self;
        (pending.is_empty() && deferred.is_empty() && carry.is_empty()).then_some(*until)
    }

    fn holds(&self, n: usize) -> bool {
        self.pending.iter().any(|p| p.0 == n) || self.deferred.contains(&n) || self.carry.iter().any(|c| c.note == n)
    }
}

/// The paragraph that an item of the text sets, as it is broken now.
pub(in crate::layout::flow) type Lines<'a, 'p> = &'a dyn Fn(usize) -> Option<&'p Paragraph>;

fn line_of(paragraph: Option<&Paragraph>, offset: usize) -> usize {
    paragraph.map_or(0, |p| p.lines.partition_point(|l| l.source.start <= offset).saturating_sub(1))
}

impl<'a> Seats<'a> {
    /// A note at one of the widths that `slots` measures.
    fn note(&self, n: usize, width: usize) -> &'a Item {
        let item = self.notes.list[n].item;
        self.slots
            .get(&item)
            .map_or_else(|| &self.objects[item - self.regular], |set| set.get(width).unwrap_or(&set[0]))
    }

    /// Depth of the notes that an item calls from one of its lines on.
    pub fn called_from(&self, index: usize, paragraph: Option<&Paragraph>, line: usize) -> f64 {
        let list = &self.notes.list;
        let called = self.notes.called(index..index + 1);
        let called = called.filter(|&n| list[n].site == Site::Text && line_of(paragraph, list[n].offset) >= line);
        let mut depth = 0.;
        for n in called {
            let item = self.note(n, 0);
            depth += if depth == 0. { self.notes.head } else { item.style.after.max(0.) };
            depth += item.height() * item.lines().max(1) as f64;
        }
        depth
    }

    /// Whether a note has other lines on a part page.
    fn apart(&self, n: usize) -> bool {
        self.slots.get(&self.notes.list[n].item).is_some_and(|set| set.len() > self.columns)
    }

    /// Whether the lines of a rest are too wide for a column.
    fn exceeds(&self, rest: &Rest, column: usize) -> bool {
        *self.widths.get(rest.width).unwrap_or(&self.widths[0]) > self.widths[column] + 0.01
    }
}

impl Live {
    /// The width that a column of the open page gives its notes. That of a
    /// part page comes after those of the columns.
    fn width(&self, seats: &Seats<'_>, column: usize) -> usize {
        if self.sheet.part { seats.columns } else { column }
    }

    fn known(&self, seats: &Seats<'_>, n: usize) -> bool {
        let item = &seats.notes.list[n].item;
        self.sheet.space.noted.contains(item) || self.sheet.desk.holds(n) || self.done.noted.contains(item)
    }

    /// Depth of the column under its text, down to the true foot. An object
    /// there that the text runs beside keeps it.
    fn under(&self, seats: &Seats<'_>, column: usize) -> f64 {
        let s = &self.sheet;
        let held = s.held_foot(column, None);
        s.height.unwrap_or(seats.height) - s.columns[column].foot - held - s.occupied(column)
    }

    /// What notes add to the foot of a column that has some or has none.
    fn stacked(&self, seats: &Seats<'_>, column: usize, fresh: bool, notes: &[usize]) -> f64 {
        let mut depth = 0.;
        let width = self.width(seats, column);
        for (i, &n) in notes.iter().enumerate() {
            let item = seats.note(n, width);
            depth += if fresh && i == 0 { seats.notes.head } else { item.style.after.max(0.) };
            depth += item.height() * item.lines().max(1) as f64;
        }
        depth
    }

    fn cost(&self, seats: &Seats<'_>, column: usize, notes: &[usize]) -> f64 {
        self.stacked(seats, column, self.sheet.columns[column].noted.is_none(), notes)
    }

    fn opens_spread(&self, seats: &Seats<'_>) -> bool {
        seats.notes.spread && self.sheet.page.is_some_and(|p| !(p as usize + seats.notes.before).is_multiple_of(2))
    }

    fn due(&self) -> &[usize] {
        let desk = &self.sheet.desk;
        if self.sheet.page.is_some_and(|p| p >= desk.until) { &desk.deferred } else { &[] }
    }

    /// How many of the notes called on the first page of a spread wait for
    /// the second, which must keep a line of its own text.
    fn waiting_for_spread(&self, seats: &Seats<'_>, column: usize, notes: &[usize]) -> usize {
        let desk = &self.sheet.desk;
        let page = self.sheet.page.unwrap_or(0);
        let mut wait = if desk.until > page { desk.deferred.clone() } else { vec![] };
        let c = &self.sheet.columns[column];
        let room = seats.height - c.foot + c.notes - self.sheet.top - c.head - seats.grid;
        notes
            .iter()
            .take_while(|&&n| {
                wait.push(n);
                self.stacked(seats, column, true, &wait) <= room + 0.01
            })
            .count()
    }

    /// Whether the line that comes to an empty column under a cut has notes
    /// that no whole column holds with it. They are divided, as they are
    /// where nothing is cut.
    pub fn divides(
        &mut self,
        seats: &Seats<'_>,
        column: usize,
        (index, line): (usize, usize),
        leading: f64,
        lines: Lines<'_, '_>,
    ) -> bool {
        if seats.notes.is_empty() || self.sheet.part || self.sheet.columns.get(column).is_none_or(|c| c.used > 0.) {
            return false;
        }
        let c = self.sheet.columns[column];
        // A column that something else shortens sends the line on.
        if self.sheet.top + c.head + c.foot >= seats.grid {
            return false;
        }
        let Some(cut) = self.sheet.cut.take() else { return false };
        let owed = self.owed(seats, column, index, (index, line + 1), lines);
        let room = self.free(seats, column);
        self.sheet.cut = Some(cut);
        owed > 0. && leading + owed > room + 0.01
    }

    /// Depth that the text from item `start` up to line `end.1` of item
    /// `end.0` takes from the foot of its column in notes.
    pub fn owed(
        &mut self,
        seats: &Seats<'_>,
        column: usize,
        start: usize,
        end: (usize, usize),
        lines: Lines<'_, '_>,
    ) -> f64 {
        if seats.notes.is_empty() {
            return 0.;
        }
        let called = seats.notes.called(start..end.0 + 1);
        if called.is_empty() && self.sheet.desk.pending.is_empty() && self.sheet.desk.deferred.is_empty() {
            return 0.;
        }
        self.strand(seats, Some(column));
        let mut notes = self.sheet.desk.pending.iter().map(|p| p.0).collect::<Vec<_>>();
        for n in called {
            let note = &seats.notes.list[n];
            if note.site == Site::Text
                && (note.at < end.0 || line_of(lines(note.at), note.offset) < end.1)
                && !self.known(seats, n)
            {
                notes.push(n);
            }
        }
        if self.opens_spread(seats) {
            notes.drain(..self.waiting_for_spread(seats, column, &notes));
        }
        notes.splice(0..0, self.due().iter().copied());
        if notes.is_empty() {
            return 0.;
        }
        // Under a cut the notes take the room below it first.
        let foot = self.under(seats, column);
        let free = if self.sheet.part { foot.max(0.) } else { self.free(seats, column).min(foot) };
        (free - (foot - self.cost(seats, column, &notes)).min(free)).max(0.)
    }

    /// Lines stand in a column, with the notes they are the first to call.
    pub(super) fn cite(
        &mut self,
        seats: &Seats<'_>,
        (index, item): (usize, &Item),
        part: ColumnPart,
        end: usize,
        wide: bool,
        lines: Lines<'_, '_>,
    ) {
        if seats.notes.is_empty() {
            return;
        }
        let column = part.column as usize;
        if let Content::Inset(_) = &item.content {
            return self.call(seats, seats.notes.in_rows(item, index, None), (!wide).then_some(column));
        }
        let mut notes = vec![];
        for n in seats.notes.called(index..index + 1) {
            let note = &seats.notes.list[n];
            if note.site == Site::Text && line_of(lines(index), note.offset) < end && !self.known(seats, n) {
                notes.push(n);
            }
        }
        if wide {
            return self.call(seats, notes, None);
        }
        if !matches!(item.content, Content::Text { .. } | Content::Designed(_)) {
            return;
        }
        self.strand(seats, Some(column));
        if !self.due().is_empty() {
            let due = std::mem::take(&mut self.sheet.desk.deferred);
            self.reserve(seats, column, &due);
        }
        notes.splice(0..0, self.sheet.desk.pending.drain(..).map(|p| p.0));
        if notes.is_empty() {
            return;
        }
        if self.opens_spread(seats) {
            let wait = self.waiting_for_spread(seats, column, &notes);
            self.sheet.desk.deferred.extend(notes.drain(..wait));
            self.sheet.desk.until = self.sheet.page.unwrap_or(0) + 1;
        }
        self.reserve(seats, column, &notes);
    }

    /// Notes called outside the lines of the text wait for it.
    pub(super) fn call(&mut self, seats: &Seats<'_>, notes: impl IntoIterator<Item = usize>, column: Option<usize>) {
        for n in notes {
            if !self.known(seats, n) {
                self.sheet.desk.pending.push((n, column));
            }
        }
    }

    /// The page is finished. The notes that found no room on it have no
    /// column of their own on the next one.
    pub(super) fn leave_notes(&mut self, seats: &Seats<'_>) {
        self.strand(seats, None);
        for p in &mut self.sheet.desk.pending {
            p.1 = None;
        }
    }

    /// The notes of a box stay under it when the text goes on elsewhere and
    /// there is room for them.
    fn strand(&mut self, seats: &Seats<'_>, next: Option<usize>) {
        if seats.notes.spread || self.sheet.desk.pending.is_empty() {
            return;
        }
        for c in (0..seats.columns).filter(|&c| next != Some(c)) {
            let here = |p: &&(usize, Option<usize>)| p.1 == Some(c);
            let notes = self.sheet.desk.pending.iter().filter(here).map(|p| p.0).collect::<Vec<_>>();
            if !notes.is_empty() && self.cost(seats, c, &notes) <= self.under(seats, c) + 0.01 {
                self.sheet.desk.pending.retain(|p| p.1 != Some(c));
                self.reserve(seats, c, &notes);
            }
        }
    }

    fn reserve(&mut self, seats: &Seats<'_>, column: usize, notes: &[usize]) {
        if notes.is_empty() {
            return;
        }
        let waiting = !self.sheet.desk.carry.is_empty();
        let width = self.width(seats, column);
        let mut rests = notes.iter().map(|&note| Rest { note, from: 0, width });
        // A continuation at another width needs its own line breaks. Keep
        // complete definitions on the template while they still fit, then
        // start the next definition at the new column measure.
        let differ = self.sheet.part && notes.iter().any(|&n| seats.apart(n));
        if !waiting {
            let mut room = self.under(seats, column);
            let fit = if differ && matches!(seats.notes.list[notes[0]].site, Site::Sheet(_)) {
                let fresh = self.sheet.columns[column].noted.is_none();
                notes
                    .iter()
                    .enumerate()
                    .take_while(|&(i, n)| {
                        room -= self.stacked(seats, column, fresh && i == 0, std::slice::from_ref(n));
                        room >= -0.01
                    })
                    .count()
            } else if self.cost(seats, column, notes) <= room + 0.01 {
                notes.len()
            } else {
                0
            };
            if fit > 0 {
                let parts = rests.by_ref().take(fit).map(|rest| (rest, seats.note(rest.note, width).lines())).collect();
                self.stand(seats, column, parts);
                if fit == notes.len() {
                    return;
                }
            }
        }
        self.sheet.desk.carry.extend(rests.map(|r| if differ { Rest { width: 0, ..r } } else { r }));
        if !waiting && !differ {
            self.go_on(seats, column);
        }
    }

    /// Set as much as the columns from `column` on can hold of the notes
    /// that go on. A column narrower than their lines takes none. Returns
    /// whether anything found a place.
    pub(super) fn go_on(&mut self, seats: &Seats<'_>, column: usize) -> bool {
        let mut progress = false;
        // A part page has one column.
        for c in column..if self.sheet.part { 1 } else { seats.columns } {
            let room = self.under(seats, c);
            let mut before = if self.sheet.columns[c].noted.is_some() { None } else { Some(seats.notes.head) };
            let mut depth = 0.;
            let mut parts = vec![];
            while let Some(rest) = self.sheet.desk.carry.pop_front() {
                if seats.exceeds(&rest, c) {
                    self.sheet.desk.carry.push_front(rest);
                    break;
                }
                let item = seats.note(rest.note, rest.width);
                let above = depth + before.take().unwrap_or(item.style.after.max(0.));
                let left = item.lines() - rest.from;
                let rows = note_rows(room, 0., above, item.height(), left);
                if rows > 0 {
                    parts.push((rest, rows));
                    depth = above + rows as f64 * item.height();
                }
                if rows < left {
                    self.sheet.desk.carry.push_front(Rest { from: rest.from + rows, ..rest });
                    break;
                }
            }
            if !parts.is_empty() {
                self.stand(seats, c, parts);
                progress = true;
            }
            if seats.notes.spread && progress || self.sheet.desk.carry.is_empty() {
                break;
            }
        }
        progress
    }

    /// Set notes at the foot of a column, over what stands there. Those that
    /// touch the ones before go under them, as they are read.
    fn stand(&mut self, seats: &Seats<'_>, column: usize, parts: Vec<(Rest, usize)>) {
        let s = &mut self.sheet;
        let page = s.page.expect("an open page");
        s.take_foot(page, column, s.held_foot(column, None));
        let fresh = s.columns[column].noted.is_none();
        let gap = |r: &Rest| seats.note(r.note, r.width).style.after.max(0.);
        let depth = parts
            .iter()
            .enumerate()
            .map(|(i, (rest, rows))| {
                let above = if fresh && i == 0 { seats.notes.head } else { gap(rest) };
                above + seats.note(rest.note, rest.width).height() * (*rows).max(1) as f64
            })
            .sum::<f64>();
        let bottom = s.height.unwrap_or(seats.height) - s.columns[column].foot;
        let mut floor = bottom;
        if let Some((top, end)) = s.columns[column].noted
            && (top - bottom).abs() < 0.5
        {
            for slice in s.space.placed.iter_mut().filter(|k| k.column == column && seats.is_note(k.item)) {
                if slice.y >= top - 0.01 && slice.y < end {
                    slice.y -= depth;
                }
            }
            floor = end;
        }
        let mut y = floor - depth;
        for (i, (rest, rows)) in parts.into_iter().enumerate() {
            y += if fresh && i == 0 { seats.notes.head } else { gap(&rest) };
            let depth = seats.note(rest.note, rest.width).height() * rows as f64;
            let item = seats.notes.list[rest.note].item;
            s.space.placed.push(Slice {
                item,
                page: page as usize,
                column,
                lines: rest.from..rest.from + rows,
                y,
                depth,
                wide: false,
                before: 0.,
                grid_end: false,
                floating: true,
            });
            s.space.noted.insert(item);
            if let Some(set) = seats.slots.get(&item) {
                s.space.sized.insert(item, set.get(rest.width).unwrap_or(&set[0]).clone());
            }
            y += depth;
        }
        let c = &mut s.columns[column];
        c.direct |= c.foot == 0.;
        c.noted = Some((bottom - depth, floor));
        c.notes += depth;
        let before = c.foot;
        c.foot += depth;
        s.record(page, column, before);
    }

    /// The notes called on a composed page, which takes no other text. They
    /// stand at its foot.
    pub fn compose(
        &mut self,
        seats: &Seats<'_>,
        page: u32,
        (index, leaf): (usize, usize),
        sheet: Option<&crate::layout::flow::fixed::Sheet>,
    ) {
        if seats.notes.is_empty() {
            return;
        }
        // The text run may already have opened this page. Claim its one
        // sheet-wide column before testing the available depth.
        self.divide(seats, page);
        let on_leaf = |&n: &usize| seats.notes.list[n].site == Site::Sheet(leaf);
        let notes = seats.notes.called(index..index + 1).filter(on_leaf).collect::<Vec<_>>();
        self.call(seats, notes, None);
        if let Some(sheet) = sheet {
            let bounds = sheet.style.content_area(page as usize);
            let mode = sheet.style.writing;
            self.sheet.height = Some(mode.depth(bounds));
            // A threaded story can occupy many successive templates. Offer
            // a note the first sheet that can still set its waiting lines
            // at their original measure, before any calls of that sheet.
            let continuing = !self.sheet.desk.carry.is_empty()
                && (mode.measure(bounds) - seats.widths[0]).abs() < 0.01
                && sheet.info.frames.iter().any(|f| f.continued_from.is_some());
            if continuing || !self.sheet.desk.pending.is_empty() || !self.due().is_empty() {
                self.sheet.columns[0].used = crate::layout::flow::notes::occupied(mode, bounds, &sheet.fragments);
            }
            if continuing {
                self.go_on(seats, 0);
            }
        }
        if !self.due().is_empty() {
            let due = std::mem::take(&mut self.sheet.desk.deferred);
            self.reserve(seats, 0, &due);
        }
        let mut notes = self.sheet.desk.pending.drain(..).map(|p| p.0).collect::<Vec<_>>();
        if self.opens_spread(seats) {
            let wait = self.waiting_for_spread(seats, 0, &notes);
            self.sheet.desk.deferred.extend(notes.drain(..wait));
            self.sheet.desk.until = page + 1;
        }
        self.reserve(seats, 0, &notes);
    }

    /// The text of a chapter ends before item `index`. Set what still waits,
    /// on new pages if need be. Returns the last page when it opened any.
    pub(super) fn clear_desk(
        &mut self,
        seats: &Seats<'_>,
        index: usize,
        cursor: &FlowCursor,
        max: usize,
    ) -> Option<u32> {
        let notes = seats.notes;
        if notes.is_empty() || index < seats.regular && notes.chapters.binary_search(&index).is_err() {
            return None;
        }
        let first = notes.chapters.partition_point(|&c| c < index).checked_sub(1).map_or(0, |i| notes.chapters[i]);
        self.call(seats, notes.gated(first..index), None);
        let column = if self.sheet.page == Some(cursor.page_index) { cursor.col_index as usize } else { 0 };
        self.strand(seats, Some(column));
        let desk = &mut self.sheet.desk;
        let mut left = std::mem::take(&mut desk.deferred);
        left.extend(desk.pending.drain(..).map(|p| p.0));
        let mut last = None;
        if !left.is_empty() {
            let columns = column..if notes.spread { column + 1 } else { seats.columns };
            let whole = |c: &usize| self.cost(seats, *c, &left) <= self.under(seats, *c) + 0.01;
            // Notes deeper than a fresh column start in a free one.
            let empty = |c: &usize| {
                let state = &self.sheet.columns[*c];
                let line = seats.note(left[0], *c).height();
                state.used <= 0. && state.noted.is_none() && self.under(seats, *c) + 0.01 >= notes.head + line
            };
            let found = if !self.sheet.desk.carry.is_empty() {
                Some(column)
            } else if self.sheet.part {
                None
            } else {
                columns.clone().find(whole).or_else(|| columns.clone().find(empty))
            };
            let target = found.unwrap_or_else(|| {
                last = Some(self.sheet.page.map_or(0, |p| p + 1));
                0
            });
            if let Some(page) = last {
                if page as usize >= max {
                    return last;
                }
                self.open(seats, page, false, None);
            }
            self.reserve(seats, target, &left);
        }
        while !self.sheet.desk.carry.is_empty() {
            let page = self.sheet.page.map_or(0, |p| p + 1);
            last = Some(page);
            if page as usize >= max {
                break;
            }
            let before = self.sheet.desk.carry.front().copied();
            self.open(seats, page, false, None);
            if self.sheet.desk.carry.front().copied() == before {
                self.stuck = true;
                break;
            }
        }
        last
    }

    /// Notes over a figure that moves up go with it, no higher than the text
    /// of their columns. Returns how far the figure may go.
    pub(super) fn ride(&mut self, seats: &Seats<'_>, from: f64, to: f64) -> f64 {
        let s = &mut self.sheet;
        let mut columns = vec![];
        let mut rise = to - from;
        for (c, state) in s.columns.iter().enumerate() {
            let text = s.top + state.head + state.used;
            if let Some((top, _)) = state.noted.filter(|&(top, _)| top >= text - 0.5 && top < from) {
                columns.push(c);
                rise = rise.max(text - top);
            }
        }
        if rise < -0.5 {
            for slice in s.space.placed.iter_mut().filter(|k| seats.is_note(k.item) && columns.contains(&k.column)) {
                if slice.y < from {
                    slice.y += rise;
                }
            }
        }
        from + rise
    }
}
