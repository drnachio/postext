//! Where the sheets of the text change. A section that asks for other
//! sheets has them from the next page on. What it sets before that page is
//! measured here once more, for the sheets that it starts on.
use super::super::{Content, Control, Item, Plan, Run, Working, flow::fixed::remake::Again, scopes::Palette};
use crate::{
    BlockId, BlockKind, Composer, HeadingSection, Result, Statistics, runtime::Job, style::PageBreak, vdt::Role,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The state of the manuscript where a section starts below the head of a
/// page.
pub(in crate::layout) struct Door {
    pub id: BlockId,
    /// The section in force before it.
    pub section: Option<Arc<HeadingSection>>,
    pub palette: Option<Palette>,
    /// The chapter that first asks for each resource named so far.
    pub seen: BTreeMap<Arc<str>, usize>,
    /// The notes called so far, by chapter.
    pub called: BTreeSet<(usize, Arc<str>)>,
    /// Those of the chapter end that are still to be set.
    pub ends: Vec<(Arc<str>, BlockId)>,
    pub ordinal: usize,
}
impl Door {
    /// The same state for a block further up.
    pub fn at(&self, id: BlockId) -> Self {
        Self {
            id,
            section: self.section.clone(),
            palette: self.palette.clone(),
            seen: self.seen.clone(),
            called: self.called.clone(),
            ends: vec![],
            ordinal: 0,
        }
    }
}

/// The text from a door on, for the sheets of the section before it.
pub(in crate::layout) struct Spill<'a> {
    pub door: &'a Door,
    pub sheet: &'a Arc<crate::Styles>,
    /// The first block of the next section.
    pub end: Option<BlockId>,
    /// How much text is enough.
    pub depth: f64,
}

/// Where a walk over the manuscript starts.
#[derive(Clone, Copy)]
pub(in crate::layout) enum Entry<'a, 'b> {
    Book,
    /// A composed page that is set again.
    Page(&'a Again<'b>),
    Spill(&'a Spill<'b>),
}

impl Spill<'_> {
    /// Whether the text ends before this block.
    pub(super) fn stops(&self, plan: &Plan<'_>, id: BlockId) -> bool {
        let own = || plan.chapters[id.chapter].block(id.index).map(|b| &b.kind);
        id != self.door.id
            && (self.end.is_some_and(|end| id >= end)
                || matches!(own(), Some(BlockKind::Begin(name)) if matches!(name.as_ref(), "part" | "composedPage")))
    }
}

/// The items of a spill. The rest of the walk leaves no trace.
pub(in crate::layout) fn spill(
    plan: &Plan<'_>,
    worker: &mut Composer,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
    spill: &Spill<'_>,
) -> Result<Vec<Item>> {
    let runs = super::walk(plan, worker, &mut vec![], stats, work, job, (None, Entry::Spill(spill)))?;
    Ok(runs.into_iter().flatten().flat_map(|run| run.items).collect())
}

/// The measures of the sheets in effect.
pub(super) struct Room {
    pub measure: f64,
    pub main: f64,
    pub wide: f64,
    pub side_text: bool,
    /// The column that takes the rest of a part: the main one, or else the
    /// narrowest.
    pub rest: f64,
}
impl Room {
    /// `main` asks for the wide column of a page whose columns differ, and
    /// for the part page otherwise.
    fn new(styles: &crate::Styles, (main, part): (bool, bool)) -> Self {
        let page = &styles.page;
        let mut frames = page.frames(0, styles.body.rtl);
        let measures = frames.iter().map(|r| page.writing.measure(*r));
        let rest = if main && !part { measures.fold(0., f64::max) } else { measures.fold(f64::INFINITY, f64::min) };
        let part = (part || main && (styles.page.side.is_none() || !styles.page.side_text)).then(|| styles.part_body());
        if let Some(Ok(part)) = part {
            let measure = part.page.writing.measure(part.page.content_area(0));
            return Self { measure, main: measure, wide: measure, side_text: false, rest };
        }
        if main {
            let measure = |r: &crate::Rect| page.writing.measure(*r);
            let widest = (0..frames.len()).rev().max_by(|&a, &b| measure(&frames[a]).total_cmp(&measure(&frames[b])));
            frames = vec![frames[widest.unwrap_or(0)]];
        }
        Self {
            measure: frames.iter().map(|r| page.writing.measure(*r)).fold(f64::INFINITY, f64::min),
            main: page.writing.measure(frames[0]),
            wide: page.writing.measure(page.content_area(0)),
            side_text: page.side.is_some() && page.side_text,
            rest,
        }
    }
}

/// A space belongs to the block below it, so it never divides the run of
/// text it stands in. One with no block below it stays on its own. A note
/// that goes to the foot of its page is no block of the text.
fn spaced(list: &mut Vec<Item>, first: &crate::Styles, cuts: &mut [Cut]) {
    let at_feet = |styles: &crate::Styles| styles.settings["footnotes"]["placement"] != "chapterEnd";
    let skips = |item: &Item| matches!(item.content, Content::Control(Control::Skip(_)));
    if !list.iter().any(skips) {
        return;
    }
    let old = std::mem::take(list);
    let mut waiting: Vec<Item> = Vec::new();
    let (mut at, mut feet) = (0, at_feet(first));
    for (i, mut item) in old.into_iter().enumerate() {
        let cut = cuts.get(at).is_some_and(|c| c.at == i);
        if cut {
            list.append(&mut waiting);
            cuts[at].at = list.len();
            feet = at_feet(&cuts[at].styles);
            at += 1;
        }
        if skips(&item) {
            waiting.push(item);
            continue;
        }
        if feet && matches!(item.role, Role::Note(_)) {
            list.push(item);
            continue;
        }
        if item.aside() || matches!(item.content, Content::Control(_)) {
            list.append(&mut waiting);
        } else {
            item.skip = waiting
                .drain(..)
                .map(|w| if let Content::Control(Control::Skip(amount)) = w.content { amount } else { 0. })
                .sum();
        }
        list.push(item);
    }
    list.append(&mut waiting);
    for cut in &mut cuts[at..] {
        cut.at = list.len();
    }
}

/// The blocks of the items after a change inside a composed page.
type Inside = Vec<BlockId>;

/// The start of a run of items, and its door when it opens no page.
struct Cut {
    at: usize,
    styles: Arc<crate::Styles>,
    door: Option<Box<Door>>,
    /// The manuscript as it is there, when it does open one.
    left: Option<Box<Door>>,
    /// A manual page break opens it.
    broken: bool,
}

/// Where the geometry of the sheets changes.
pub(super) struct Sheets {
    pub room: Room,
    /// What is measured: the main column, or else the part page.
    main: (bool, bool),
    /// The sheets stay as they are.
    held: bool,
    first: Arc<crate::Styles>,
    current: Arc<crate::Styles>,
    cuts: Vec<Cut>,
    /// The items counted so far, and their depth.
    reached: (usize, f64),
}
impl Sheets {
    pub fn new(first: &Arc<crate::Styles>, main: (bool, bool), held: bool) -> Self {
        let (room, current) = (Room::new(first, main), first.clone());
        Self { room, main, held, first: first.clone(), current, cuts: vec![], reached: (0, 0.) }
    }

    /// Whether the list holds as much text as the spill asks for.
    pub fn reaches(&mut self, spill: &Spill<'_>, list: &[Item]) -> bool {
        let (from, depth) = &mut self.reached;
        *depth += list.get(*from..).unwrap_or_default().iter().map(|i| i.height() * i.lines() as f64).sum::<f64>();
        *from = list.len();
        *depth >= spill.depth
    }

    /// Whether the wanted sheets start after the page that is open.
    pub fn waits(&self, wanted: &Arc<crate::Styles>) -> bool {
        !self.held && !Arc::ptr_eq(wanted, &self.current)
    }

    /// A section starts here, with the space asked for above it.
    pub fn turn(&mut self, wanted: &Arc<crate::Styles>, list: &mut Vec<Item>, notes: &mut Vec<Item>, door: Door) {
        let space = |i: &&Item| matches!(i.content, Content::Control(Control::Skip(_)));
        let at = list.len() - list.iter().rev().take_while(space).count();
        self.cut(wanted, at, (list, notes), Some(Box::new(door)));
    }

    /// The notes of the text so far stay with it.
    fn cut(
        &mut self,
        wanted: &Arc<crate::Styles>,
        mut at: usize,
        (list, notes): (&mut Vec<Item>, &mut Vec<Item>),
        door: Option<Box<Door>>,
    ) {
        if wanted.settings["footnotes"]["placement"] != "chapterEnd" && !notes.is_empty() {
            let count = notes.len();
            list.splice(at..at, notes.drain(..));
            at += count;
        }
        let mut breaks = list[at..].iter().filter_map(|i| match &i.content {
            Content::Control(Control::Break { target, manual, .. }) => Some(*manual && *target != PageBreak::Column),
            Content::Control(Control::EndPart) => Some(false),
            _ => None,
        });
        let broken = door.is_none() && breaks.next() == Some(true);
        self.cuts.push(Cut { at, styles: wanted.clone(), door, left: None, broken });
        self.current = wanted.clone();
        self.room = Room::new(wanted, self.main);
    }

    /// Take the wanted sheets if the text opens a page here.
    pub fn enter(&mut self, wanted: &Arc<crate::Styles>, turns: bool, list: &mut Vec<Item>, notes: &mut Vec<Item>) {
        if self.held || Arc::ptr_eq(wanted, &self.current) {
            return;
        }
        // The controls that opened this page belong to it.
        let from = self.cuts.last().map_or(0, |c| c.at);
        let mut at = list.len();
        let mut fresh = turns;
        while at > from {
            match &list[at - 1].content {
                Content::Control(Control::Break { target, .. }) if *target != PageBreak::Column => fresh = true,
                Content::Control(Control::EndPart) => fresh = true,
                Content::Control(Control::Number(_)) => (),
                _ => break,
            }
            at -= 1;
        }
        let below = self.cuts.last().is_some_and(|c| c.door.is_some());
        if !fresh && (at > from || below) {
            return;
        }
        self.cut(wanted, at, (list, notes), None);
    }

    /// Objects of the text so far may still wait for a page at this change.
    pub fn leave(&mut self, door: Option<Door>) {
        if let Some(cut) = self.cuts.last_mut().filter(|_| door.is_some()) {
            cut.left = door.map(Box::new);
        }
    }

    /// The changes at titles that a composed page has outside its frames,
    /// each with the text that follows it so far.
    pub fn inside(&self, page: BlockId, list: &[Item]) -> Vec<Inside> {
        let within = |cut: &&Cut| cut.door.as_ref().or(cut.left.as_ref()).is_some_and(|d| d.id > page);
        let count = self.cuts.iter().rev().take_while(within).count();
        let ids = |cut: &Cut| list.get(cut.at..).unwrap_or_default().iter().map(|i| i.id).collect();
        self.cuts[self.cuts.len() - count..].iter().map(ids).collect()
    }

    /// That page is closed now. Its frames are one item of the list, and the
    /// text outside them stands after it, in the same order. The notes that
    /// the frames call, `framed`, stay with them.
    pub fn after(&mut self, inside: Vec<Inside>, framed: &[BlockId], (list, notes): (&mut Vec<Item>, &mut Vec<Item>)) {
        if inside.is_empty() {
            return;
        }
        let sheets = |i: &Item| matches!(i.content, Content::Control(Control::Sheets(_)));
        let from = list.iter().rposition(sheets).map_or(0, |n| n + 1);
        let first = self.cuts.len() - inside.len();
        for (cut, ids) in self.cuts[first..].iter_mut().zip(inside) {
            cut.at = ids.iter().rev().fold(list.len(), |at, id| {
                // What the frames took is not found here.
                list[from..at].iter().rposition(|i| i.id == *id).map_or(at, |n| from + n)
            });
        }
        let (own, rest): (Vec<_>, Vec<_>) = notes.drain(..).partition(|n| framed.contains(&n.id));
        *notes = rest;
        self.cuts[first..].iter_mut().for_each(|cut| cut.at += own.len());
        list.splice(from..from, own);
    }

    /// Forget the changes in text that has been left out of the list.
    pub fn within(&mut self, len: usize) {
        self.cuts.retain(|c| c.at < len);
    }

    pub fn runs(mut self, mut list: Vec<Item>) -> Vec<Run> {
        spaced(&mut list, &self.first, &mut self.cuts);
        let mut runs = Vec::with_capacity(self.cuts.len() + 1);
        let mut followed = false;
        for Cut { at, styles, door, left, broken } in self.cuts.into_iter().rev() {
            // A title in a frame can change the sheets, and no text of the
            // flow follows before the next change or the end.
            if at >= list.len() {
                continue;
            }
            runs.push(Run {
                styles,
                items: list.split_off(at),
                wide: vec![],
                parted: vec![],
                door,
                left,
                broken: followed,
            });
            followed = broken;
        }
        if !list.is_empty() || runs.is_empty() {
            runs.push(Run {
                styles: self.first,
                items: list,
                wide: vec![],
                parted: vec![],
                door: None,
                left: None,
                broken: followed,
            });
        }
        runs.reverse();
        runs
    }
}
