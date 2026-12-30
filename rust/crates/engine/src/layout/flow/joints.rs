//! A section that starts below the head of a page and asks for other
//! sheets. Its text stands on the page that is open as it is, and the next
//! page has the sheets of whatever comes first on it. Each stretch of pages
//! of one geometry is placed with the text that follows it, measured for
//! these sheets, and gives way at the page where the sheets change.
use super::{
    Content, Control, Item, Numbering, PageBreak, Pagination, Plan, Role, Settled, fixed, floats, leftover, others,
    spaces, turns,
};
use crate::{
    BlockId, Composer, Diagnostic, Measures, Result, Statistics, Styles,
    layout::{
        Measured, Run, Working, measure,
        objects::{self, Measure},
    },
    runtime::Job,
    vdt::Influence,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

mod blanks;

/// How a run meets the ones beside it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Joint {
    /// The text before it is of the same chapter.
    pub goes_on: bool,
    /// Lines of its first item that stand on the page before.
    pub line: usize,
    /// The first page that another run sets.
    pub until: usize,
    /// How many of its first items are objects that wait for a page.
    pub carried: usize,
    /// A manual page break follows the last item.
    pub broken: bool,
    /// A sheet of another kind holds text of the same chapter.
    pub shares: bool,
}

impl Joint {
    pub const WHOLE: Self =
        Self { goes_on: false, line: 0, until: usize::MAX, carried: 0, broken: false, shares: false };
}

/// Tells the first page that another run sets, once the pages are placed.
pub(super) type Until<'a> = &'a dyn Fn(&[Item], &Pagination) -> usize;

/// An item, by what does not change with its measure.
type Name = (BlockId, Option<Arc<str>>, u8, usize);

fn names(items: &[Item]) -> Vec<Name> {
    let mut seen = BTreeMap::<(BlockId, Option<Arc<str>>, u8), usize>::new();
    let name = |item: &Item| {
        let kind = match item.content {
            Content::HeadingAnchor(_) => 0,
            // One title can have a design on some sheets only.
            Content::Designed(_) | Content::Text { .. } => 1,
            Content::Display(_) => 2,
            Content::Inset(_) => 3,
            Content::Control(_) => 4,
        };
        let n = seen.entry((item.id, item.anchor.clone(), kind)).or_default();
        *n += 1;
        (item.id, item.anchor.clone(), kind, *n)
    };
    items.iter().map(name).collect()
}

fn depth(items: &[Item]) -> f64 {
    items.iter().map(|i| i.height() * i.lines() as f64).sum()
}

pub(super) fn width(styles: &Styles) -> f64 {
    let page = &styles.page;
    page.frames(0, styles.body.rtl).iter().map(|f| page.writing.measure(*f)).fold(f64::INFINITY, f64::min)
}

/// The measure that text is first set at: the one of the first column.
pub(super) fn opening(styles: &Styles) -> f64 {
    let page = &styles.page;
    page.writing.measure(page.frames(0, styles.body.rtl)[0])
}

/// The depth of a full column.
fn full(styles: &Styles) -> f64 {
    styles.page.writing.depth(styles.page.content_area(0))
}

/// Where a stretch of pages starts.
#[derive(Default)]
struct Head {
    run: usize,
    item: usize,
    line: usize,
    page: usize,
    /// The first item, when some of its lines are placed.
    begun: Option<(Content, Option<Arc<Measured>>)>,
    /// Objects that wait for a page.
    carried: Vec<Item>,
    /// The same at the measure of the main column, where that differs.
    wide: Vec<Item>,
    /// Objects of the text ahead that have their place already.
    done: BTreeSet<(usize, Name)>,
    numbers: BTreeMap<usize, Numbering>,
}

/// Where an item of a stretch comes from: its run and its place there.
/// Objects carried from before have none.
type Origin = Option<(usize, usize)>;

type Record = (BlockId, Option<Arc<Measured>>);

#[derive(Default)]
struct Stretch {
    items: Vec<Item>,
    wide: Vec<Item>,
    origins: Vec<Origin>,
    /// The text as these sheets measure it, when others own it.
    records: Vec<Record>,
    /// More text follows on the same sheets, further than was asked for.
    open: bool,
    /// What takes whole pages of its own, and starts the next stretch.
    stop: Option<(usize, usize)>,
}

/// The page where the sheets change, and the first item on it.
struct Turn {
    page: usize,
    item: usize,
    line: usize,
}

struct Chain<'a, 'p> {
    plan: &'a Plan<'p>,
    runs: &'a [Run],
    names: Vec<Vec<Name>>,
    /// The first block after these runs.
    after: Option<BlockId>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn settle(
    plan: &Plan<'_>,
    worker: &mut Composer,
    (runs, after): (&[Run], Option<BlockId>),
    start: usize,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
) -> Result<Vec<Settled>> {
    let chain = Chain { plan, runs, names: runs.iter().map(|r| names(&r.items)).collect(), after };
    let scratch = || Working { heading_positions: work.heading_positions.clone(), ..Working::new(plan.chapters, None) };
    let mut scratch = [scratch(), scratch()];
    // Text that can be broken again from any of its lines.
    let record = |id: BlockId| work.measured.get(id.chapter)?.get(id.index)?.as_deref();
    let text = |i: &&Item| matches!(i.content, Content::Text { generated: None, .. }) && turns::eligible(&i.role);
    let pliable: BTreeSet<BlockId> = (runs.iter().flat_map(|r| &r.items).filter(text).map(|i| i.id))
        .filter(|id| record(*id).is_some_and(|m| m.poem.is_none()))
        .collect();
    let mut head = Head { page: start, ..Head::default() };
    let mut out = vec![];
    // A page or two are enough to find most changes.
    let mut reach = 2.;
    loop {
        job.cancel.check()?;
        let styles = &runs[head.run].styles;
        let mut stretch = chain.stretch(&head, reach, worker, stats, &mut scratch, job)?;
        let known: BTreeMap<_, _> = names(&stretch.items).into_iter().zip(0..).collect();
        // The objects of the text are gathered at its end.
        let places = |items: &[Item]| -> Vec<Option<usize>> {
            names(items).iter().map(|name| known.get(name).copied()).collect()
        };
        let mut records = std::mem::take(&mut stretch.records);
        let turn =
            |items: &[Item], placed: &Pagination| chain.turn(&head, &stretch, &places(items), items, placed, &pliable);
        let mut found = vec![];
        let local = Plan { styles, ..*plan };
        let run = Run {
            styles: styles.clone(),
            items: stretch.items.clone(),
            wide: stretch.wide.clone(),
            parted: vec![],
            door: None,
            left: None,
            broken: false,
        };
        let broken = !stretch.open && stretch.stop.is_none() && runs[runs.len() - 1].broken;
        let carried = head.carried.len();
        let joint =
            Joint { goes_on: !out.is_empty(), line: head.line, until: usize::MAX, carried, broken, shares: true };
        let until = |items: &[Item], placed: &Pagination| turn(items, placed).map_or(usize::MAX, |turn| turn.page);
        exchange(work, &mut records);
        let set = super::place(&local, worker, run, (head.page, joint, &until), &mut found, stats, work, job);
        exchange(work, &mut records);
        let mut set = set?;
        let turn = turn(&set.items, &set.placed);
        if turn.is_none() && stretch.open {
            reach *= 4.;
            continue;
        }
        reach = 2.;
        for (page, change) in std::mem::take(&mut head.numbers) {
            set.placed.numbers.entry(page).or_insert(change);
        }
        let next = match turn {
            Some(turn) => {
                let places = places(&set.items);
                Some(chain.cut(&mut set, &turn, (&stretch, &places), worker, (work, stats, job))?)
            }
            None => stretch.stop.map(|(run, item)| {
                let last = set.placed.last_page(usize::MAX).map_or(head.page, |p| p + 1);
                set.pages.end = last;
                Head { run, item, page: last, ..Head::default() }
            }),
        };
        // The book keeps this text at the measure of its own section, so an
        // edit cannot start from the lines that stand here.
        if let Some(last) = set.placed.slices.iter().filter(|s| !s.floating).map(|s| set.items[s.item].id).max() {
            let ids = records.iter().map(|(id, _)| *id).filter(|id| *id <= last);
            work.influence.extend(ids.map(|id| (id, Influence::Pinned)));
        }
        let end = set.pages.end;
        found.retain(|d| if let Some(page) = d.page { page < end } else { !diagnostics.contains(d) });
        diagnostics.append(&mut found);
        out.push(set);
        match next {
            Some(next) => head = next,
            None => return Ok(out),
        }
    }
}

/// Put these measurements in the place of those that the book keeps.
fn exchange(work: &mut Working<'_>, records: &mut [Record]) {
    for (id, record) in records {
        std::mem::swap(&mut work.measured[id.chapter][id.index], record);
    }
}

impl Chain<'_, '_> {
    fn same(&self, a: usize, b: usize) -> bool {
        Arc::ptr_eq(&self.runs[a].styles, &self.runs[b].styles)
    }

    /// The items of the sheets of `head`, and `reach` pages of what follows
    /// as these sheets set it.
    fn stretch(
        &self,
        head: &Head,
        reach: f64,
        worker: &mut Composer,
        stats: &mut Statistics,
        [scratch, main]: &mut [Working<'_>; 2],
        job: &mut Job<'_>,
    ) -> Result<Stretch> {
        let sheet = &self.runs[head.run].styles;
        let page = &sheet.page;
        let frames = page.frames(0, sheet.body.rtl);
        let enough = reach * frames.iter().map(|f| page.writing.depth(*f)).sum::<f64>();
        let gathered = sheet.settings["footnotes"]["placement"] == "chapterEnd";
        let mut out = Stretch::default();
        for item in &head.carried {
            out.items.push(item.clone());
            out.origins.push(None);
        }
        out.wide.extend(head.wide.iter().cloned());
        let mut found = 0.;
        for (run, own) in self.runs.iter().enumerate().skip(head.run) {
            let from = if run == head.run { head.item } else { 0 };
            let gone: BTreeSet<_> = self.names[run][..from].iter().collect();
            let free = |name: &Name| !gone.contains(name) && !head.done.contains(&(run, name.clone()));
            if run > head.run && found >= enough {
                out.open = true;
                break;
            }
            let set = if self.same(run, head.run) {
                let mut items = own.items.clone();
                if run == head.run
                    && let Some((set, record)) = &head.begun
                {
                    items[from].content = set.clone();
                    out.records.extend(record.iter().map(|r| (own.items[from].id, Some(r.clone()))));
                }
                out.wide.extend(own.wide.iter().zip(names(&own.wide)).filter(|(_, n)| free(n)).map(|(i, _)| i.clone()));
                items
            } else {
                let spill = measure::Spill {
                    door: own.door.as_ref().expect("a section below the head of a page"),
                    sheet,
                    end: self
                        .runs
                        .get(run + 1)
                        .and_then(|r| r.door.as_ref().map(|d| d.id).or_else(|| r.items.first().map(|i| i.id)))
                        .or(self.after),
                    depth: enough - found,
                };
                let mut items = measure::spill(self.plan, worker, stats, scratch, job, &spill)?;
                if others::main_column(sheet).is_some() {
                    let plan = Plan { main_measure: true, ..*self.plan };
                    out.wide.extend(measure::spill(&plan, worker, stats, main, job, &spill)?);
                }
                let (door, last) = (spill.door.id, items.iter().map(|i| i.id).max());
                for (chapter, records) in scratch.measured.iter().enumerate().skip(door.chapter) {
                    let id = |index| BlockId { chapter, index };
                    let set = records.iter().enumerate().filter(|(n, r)| r.is_some() && id(*n) >= door);
                    out.records.extend(set.filter(|(n, _)| Some(id(*n)) <= last).map(|(n, r)| (id(n), r.clone())));
                }
                if let (Some(a), Some(b)) = (items.first_mut(), own.items.first()) {
                    a.skip = b.skip;
                }
                // The space above the next section is written with that section.
                let last = |set: &[Item]| set.iter().rposition(|i| !matches!(i.role, Role::Note(_)));
                let space = |set: &[Item]| last(set).filter(|&n| spaces(&set[n]));
                while let Some(at) = space(&items).filter(|_| space(&own.items).is_none()) {
                    items.remove(at);
                }
                if (full(&own.styles) - full(sheet)).abs() > 0.01 {
                    for item in &mut items {
                        match (&mut item.content, &item.role) {
                            (Content::Inset(frame), _) => Arc::make_mut(frame).column = Some(full(&own.styles)),
                            (_, Role::Heading(_)) => Arc::make_mut(&mut item.style).column = Some(full(&own.styles)),
                            _ => (),
                        }
                    }
                }
                items
            };
            let spilled = !self.same(run, head.run);
            let short = spilled && depth(&set) < enough - found;
            let set_names = if spilled { names(&set) } else { self.names[run].clone() };
            let places: BTreeMap<_, _> = self.names[run].iter().zip(0..).collect();
            // The notes at the foot of the pages come after the text.
            let foot = |item: &Item| matches!(item.role, Role::Note(_)) && !gathered;
            let ends = own.items.iter().rposition(|item| !foot(item)).unwrap_or(0);
            let (mut at, mut reached) = (from, from);
            for (item, name) in set.into_iter().zip(set_names).skip(if spilled { 0 } else { from }) {
                at = places.get(&name).copied().unwrap_or(at);
                if !foot(&item) {
                    reached = at;
                }
                if run > head.run {
                    found += depth(std::slice::from_ref(&item));
                }
                if free(&name) {
                    out.items.push(item);
                    out.origins.push(Some((run, at)));
                }
            }
            if spilled && reached < ends {
                if short {
                    out.stop = Some((run, reached + 1));
                } else {
                    out.open = true;
                }
                break;
            }
        }
        Ok(out)
    }

    /// The first page that another section heads. A page that starts with
    /// the rest of a note, or of columns in a box, keeps the sheets before it.
    fn turn(
        &self,
        head: &Head,
        stretch: &Stretch,
        places: &[Option<usize>],
        items: &[Item],
        placed: &Pagination,
        pliable: &BTreeSet<BlockId>,
    ) -> Option<Turn> {
        let mut firsts = BTreeMap::new();
        for s in placed.slices.iter().filter(|s| !s.floating) {
            firsts.entry(s.page).or_insert((s.item, s.lines.start));
        }
        for (&page, &(item, _)) in &placed.fixed {
            firsts.insert(page, (item, 0));
        }
        let apart = opening(&self.runs[head.run].styles);
        let turn = |(&page, &(item, line)): (&usize, &(usize, usize))| {
            let at = places[item]?;
            let (run, _) = stretch.origins[at]?;
            if page <= head.page || self.same(run, head.run) {
                return None;
            }
            // Objects that go under a manual break have taken this page.
            let (run, own) = stretch.origins[at]?;
            let above = if own > 0 { self.runs[run].items.get(own - 1) } else { self.runs[run - 1].items.last() };
            let carried = |s: &super::Slice| {
                s.floating
                    && s.page == page
                    && places[s.item].is_none_or(|o| o < at)
                    && !matches!(items[s.item].role, Role::Note(_))
            };
            if line == 0 && above.is_some_and(leftover::manual) && placed.slices.iter().any(carried) {
                return None;
            }
            if line > 0 {
                let own = &self.runs[run].items[stretch.origins[at]?.1];
                let goes_on = match (&items[item].content, &own.content) {
                    (Content::Text { .. }, _) => {
                        let even = (opening(&self.runs[run].styles) - apart).abs() < 1e-6;
                        even || pliable.contains(&items[item].id)
                    }
                    // Columns beside each other stop at rows of their own.
                    (Content::Inset(_), Content::Inset(_)) => !placed.streams.contains_key(&(item, line)),
                    (Content::Display(a), Content::Display(b)) => {
                        let rows =
                            |d: &crate::layout::Display| d.divided.as_ref().filter(|t| t.inline).map(|t| t.len());
                        rows(a).is_some_and(|n| rows(b) == Some(n))
                    }
                    _ => false,
                };
                if !goes_on {
                    return None;
                }
            }
            let floats = || placed.slices.iter().filter(|s| s.floating);
            let divided = floats().any(|s| {
                let note = &items[s.item];
                let earlier = || {
                    let rows = |i| (i == item).then_some(0..line);
                    (0..item + usize::from(line > 0)).any(|i| floats::calls(self.plan, &items[i], rows(i), note))
                };
                s.page == page && matches!(note.role, Role::Note(_)) && earlier()
                    || s.page >= page && floats().any(|o| o.item == s.item && o.page < page)
            });
            (!divided).then_some(Turn { page, item, line })
        };
        // The last break of the book can open a page with nothing on it.
        let blank = || {
            let page = placed.requested_pages.checked_sub(1).filter(|_| self.after.is_none())?;
            let breaks = |i: &Item| matches!(i.content, Content::Control(Control::Break { .. }));
            let last = firsts.last_key_value().is_none_or(|(last, _)| *last < page);
            turn((&page, &(items.iter().rposition(breaks).filter(|_| last)?, 0)))
        };
        firsts.iter().find_map(turn).or_else(blank)
    }

    /// End `set` before the turn and tell what the next stretch starts with.
    fn cut(
        &self,
        set: &mut Settled,
        turn: &Turn,
        (stretch, places): (&Stretch, &[Option<usize>]),
        worker: &mut Composer,
        (work, stats, job): (&mut Working<'_>, &mut Statistics, &mut Job<'_>),
    ) -> Result<Head> {
        let first = places[turn.item].expect("an item of the stretch");
        let (run, mut item) = stretch.origins[first].expect("an item of its run");
        let own = &self.runs[run].items;
        // What opened the page belongs to it.
        while turn.line == 0 && item > 0 && opens(&own[item - 1]) {
            item -= 1;
        }
        let mut end = turn.page;
        // It asks for its page again, blank ones and all.
        let asks = turn.line == 0
            && (opens(&own[item]) || !matches!(own[item].style.break_before, PageBreak::Auto | PageBreak::Column));
        if asks || stretch.origins[first] != Some((run, item)) {
            end = set.placed.last_page(end).map_or(end, |last| last + 1);
        }
        end = leftover::from(set, end).clamp((set.pages.start + 1).min(end), end);
        let mut head = Head { run, item, line: turn.line, page: end, ..Head::default() };
        let styles = &self.runs[run].styles;
        let first_column = opening(styles);
        let door = self.runs[run].door.as_deref().or(self.runs[run].left.as_deref());
        let text = &set.items[turn.item];
        let mut start = None;
        if turn.line > 0 {
            let id = text.id;
            let apart = (first_column - opening(&set.styles)).abs() >= 1e-6;
            let mut record = None;
            let mut content = text.content.clone();
            match (&mut content, &own[item].content) {
                (Content::Text { paragraph, .. }, _) => {
                    let base = work.measured[id.chapter][id.index].clone();
                    if apart && let Some(base) = &base {
                        let to = Measures::uniform(&first_column);
                        fixed::tail(worker, base, &base.style, paragraph, turn.line, &to)?;
                    }
                    start = paragraph.lines.get(turn.line).map(|l| l.source.start);
                    record = base.map(|base| Arc::new(base.with_lines(paragraph.clone(), first_column)));
                }
                (Content::Inset(frame), Content::Inset(next)) => {
                    let mut again = |child: &Item, line: usize, inner: f64| {
                        let Content::Text { paragraph, generated: None, .. } = &child.content else { return Ok(None) };
                        let id = child.id;
                        let base = work.measured.get(id.chapter).and_then(|c| c.get(id.index)?.as_deref());
                        let Some(base) = base.filter(|b| b.poem.is_none()) else { return Ok(None) };
                        if child.role == Role::Code && base.paragraph.lines.len() == paragraph.lines.len() {
                            return Ok(Some(base.paragraph.clone()));
                        }
                        let mut paragraph = paragraph.clone();
                        fixed::tail(worker, base, &base.style, &mut paragraph, line, &Measures::uniform(&inner))?;
                        Ok(Some(paragraph))
                    };
                    if let Some(set) = frame.resumed(turn.line, next, &mut again)? {
                        *frame = Arc::new(set);
                    }
                }
                (content, own) => *content = own.clone(),
            }
            // A box with a part in the text goes on in the text.
            if let Content::Inset(frame) = &mut content {
                let frame = Arc::make_mut(frame);
                frame.floating = None;
                // A deeper sheet could hold it whole, but it has begun.
                frame.keep &= frame.depth(0..frame.rows()) > full(styles);
            }
            work.influence.insert(id, Influence::Pinned);
            head.begun = Some((content, record));
        }
        let mut told = BTreeSet::new();
        for s in set.placed.slices.iter().filter(|s| s.floating) {
            let float = &set.items[s.item];
            if !told.insert(s.item) {
                continue;
            }
            let origin = places[s.item].and_then(|at| Some((at, stretch.origins[at]?)));
            let named = |at: usize| {
                at > first
                    && start.is_some_and(|start| {
                        floats::citation_offset(self.plan, text.id, float).is_some_and(|named| named < start)
                    })
            };
            // The titles over a box can leave the page where it asked for its
            // place. It waits from there.
            let waited = turn.line == 0
                && s.page >= end
                && matches!(float.content, Content::Inset(_))
                && set.placed.space.asked_before(s.item, end);
            let before = origin.is_none_or(|(at, _)| at < first || named(at)) || waited;
            if s.page >= end {
                if before {
                    head.carried.push(leftover::again(self.plan, worker, float, (door, styles), stats, job)?);
                    if others::main_column(styles).is_some() {
                        let plan = Plan { main_measure: true, ..*self.plan };
                        head.wide.push(leftover::again(&plan, worker, float, (door, styles), stats, job)?);
                    }
                }
            } else if !before && let Some((_, (run, item))) = origin {
                head.done.insert((run, self.names[run][item].clone()));
            }
            if let Some((_, (run, item))) = origin.filter(|_| before && s.page >= end) {
                head.done.insert((run, self.names[run][item].clone()));
            }
        }
        head.numbers = set.placed.numbers.range(end..=end).map(|(k, v)| (*k, *v)).collect();
        set.placed.keep_before(end);
        set.pages.end = end;
        Ok(head)
    }
}

/// A control that the page after it repeats without harm.
fn opens(item: &Item) -> bool {
    match &item.content {
        Content::Control(Control::Break { target, .. }) => *target != PageBreak::Column,
        Content::Control(Control::Number(_)) => true,
        _ => false,
    }
}

/// A picture or a table that waits for a page, at the measure it finds there.
pub(super) fn again(plan: &Plan<'_>, worker: &mut Composer, item: &Item, width: f64) -> Result<Item> {
    if let Content::Display(_) = &item.content
        && let Some(key) = &item.anchor
        && let Some(resource) = plan.doc.resource(key)
    {
        let mut made = objects::cited(plan, worker, item.id, key, resource, Measure::Column(width), None)?;
        made.retain(|made| made.floats().is_some());
        if made.len() == 1 {
            return Ok(made.remove(0));
        }
    }
    Ok(item.clone())
}
