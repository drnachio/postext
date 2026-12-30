//! Whether a box that floats stays in the text. One that is taller than a
//! column, and that a cut can divide, does. The depth is the one that it has
//! in the column where the text stands when it comes to the box, so where the
//! columns differ in width the text has to be placed first.
use super::Item;
use crate::{
    BlockId,
    layout::{
        Content, Control, PageBreak, Plan, Run, Working,
        flow::{Settled, others},
        inset::Cursor,
    },
    vdt::Role,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

/// How often the answer for a box can change while the answers before it
/// stand.
const CHANGES: u8 = 2;

/// How often the columns are read for each box.
const READINGS: usize = 6;

#[derive(Clone, Copy)]
struct Answer {
    stays: bool,
    changes: u8,
}

/// Where a title came to first, and whether it left that column with what
/// follows it.
#[derive(Clone, Copy)]
pub(in crate::layout::flow) struct Came {
    at: (u32, u32),
    left: bool,
}

/// Where the titles right over these boxes came to in one placement.
pub(in crate::layout::flow) type Titles = BTreeMap<BlockId, Option<Came>>;

/// The boxes for which the column makes a difference.
#[derive(Default)]
pub(in crate::layout::flow) struct Stays {
    boxes: BTreeMap<usize, Answer>,
    names: BTreeMap<BlockId, usize>,
    /// Boxes that wait for a page already.
    waiting: BTreeSet<BlockId>,
    /// Whether the run has stanzas that keep their lines in every column.
    poems: bool,
    /// Those of them that the columns break again.
    pub turned: BTreeSet<BlockId>,
    items: Vec<Item>,
    others: others::Others,
    height: f64,
    readings: usize,
    titles: RefCell<Titles>,
    /// Those of the last placement, for the pages that the next one keeps.
    known: RefCell<Titles>,
}

/// Whether a box is taller than a full column and can be divided.
fn stays(item: &Item, height: f64) -> bool {
    let Content::Inset(frame) = &item.content else { return false };
    item.height() > height + 0.01 && frame.cut(Cursor::default(), height, height).is_some()
}

type Places = BTreeMap<BlockId, (usize, usize)>;

impl Stays {
    /// The first `carried` items of the run wait for a page.
    pub fn new(plan: &Plan<'_>, work: &Working<'_>, run: &Run, carried: usize) -> Self {
        let page = &plan.styles.page;
        let height = page.writing.depth(page.content_area(0));
        let waiting = run.items[..carried].iter().map(|i| i.id).collect();
        let mut own = Self { height, waiting, ..Self::default() };
        own.poems = run.wide.iter().any(|i| i.style.poem.is_some());
        let floats = |i: &Item| matches!(&i.content, Content::Inset(f) if f.floating.is_some() && f.pin.is_none());
        if run.wide.is_empty() || !run.items.iter().any(floats) {
            return own;
        }
        let others = others::Others::new(plan, work, &run.items, run.wide.clone(), run.parted.clone());
        let main = others::main_column(plan.styles).and_then(|c| c.iter().position(|&wide| wide)).unwrap_or(0);
        for (i, item) in run.items.iter().enumerate().skip(carried).filter(|(_, item)| floats(item)) {
            let first = stays(item, height);
            let all = [false, true].map(|part| others.set(i, part).map_or(first, |o| stays(o, height)));
            if all != [first; 2] {
                let stays = others.at(i, (0, main as u32)).map_or(first, |o| stays(o, height));
                own.boxes.insert(i, Answer { stays, changes: 0 });
                own.names.insert(item.id, i);
            }
        }
        if !own.boxes.is_empty() {
            let titles = own.boxes.keys().filter_map(|&i| title(&run.items[..i])).map(|id| (id, None)).collect();
            own.titles = RefCell::new(titles);
            (own.items, own.others) = (run.items.clone(), others);
        }
        own
    }

    /// The text needs one placement only.
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty() && !self.poems
    }

    /// The answer took what several placements said.
    pub fn weighed(&self) -> bool {
        !self.boxes.is_empty() || !self.turned.is_empty()
    }

    /// Look for stanzas that a placement sets off the sheet.
    pub fn turn(&mut self, set: &Settled) -> bool {
        let known = self.turned.len();
        self.turned.extend(others::off_sheet(set));
        self.turned.len() > known
    }

    pub fn stays(&self, item: &Item) -> bool {
        if self.waiting.contains(&item.id) {
            return false;
        }
        let known = self.names.get(&item.id).and_then(|i| self.boxes.get(i));
        known.map_or_else(|| stays(item, self.height), |a| a.stays)
    }

    /// Whether a box that floats would stay in the text of a column.
    pub fn leaves(&self, item: &Item, at: (u32, u32)) -> bool {
        let known = self.names.get(&item.id).filter(|i| self.boxes.get(i).is_some_and(|a| !a.stays));
        known.is_some_and(|&i| stays(self.others.at(i, at).map_or(&self.items[i], |o| o), self.height))
    }

    /// The text is placed from the start.
    pub fn starts(&self) {
        *self.known.borrow_mut() = self.titles.borrow().clone();
        self.titles.borrow_mut().values_mut().for_each(|known| *known = None);
    }

    /// These blocks stand as the last placement left them.
    pub fn keeps(&self, kept: std::ops::Range<BlockId>) {
        for (id, known) in self.titles.borrow_mut().range_mut(kept) {
            *known = self.known.borrow().get(id).copied().flatten();
        }
    }

    /// A band is placed again from a block on.
    pub fn starts_over(&self, id: BlockId, page: u32) {
        for (_, known) in self.titles.borrow_mut().range_mut(id..) {
            *known = known.filter(|k| k.at.0 < page);
        }
    }

    /// What the text that was placed last says of the titles.
    pub fn told(&self) -> Titles {
        self.titles.borrow().clone()
    }

    /// A title found a place, which it can still leave.
    pub fn came(&self, item: &Item, at: (u32, u32)) {
        if let Some(known) = self.titles.borrow_mut().get_mut(&item.id)
            && !known.is_some_and(|k| k.left && at > k.at)
        {
            *known = Some(Came { at, left: false });
        }
    }

    /// The last titles of a column leave it.
    pub fn left(&self, at: (u32, u32)) {
        for known in self.titles.borrow_mut().values_mut().flatten().filter(|k| k.at == at) {
            known.left = true;
        }
    }

    /// Whether a box stays in the text that comes to it in a column, and
    /// whether that holds for good. Text that comes to a box under a title
    /// asks before the title leaves with what follows. If the box stayed and
    /// took the title along, it asks again.
    fn stays_at(&self, i: usize, at: (u32, u32), stayed: bool) -> (bool, bool) {
        let stays = |at| stays(self.others.at(i, at).map_or(&self.items[i], |o| o), self.height);
        let first = title(&self.items[..i]).and_then(|id| self.titles.borrow().get(&id).copied().flatten());
        let Some(first) = first.filter(|came| came.left && came.at < at).map(|came| came.at) else {
            return (stays(at), false);
        };
        let first = stays(first);
        if stayed && first && !stays(at) { (false, true) } else { (first, false) }
    }

    /// Whether the text that a page holds leads to the same answers for the
    /// boxes up to `next`. A cut that moves the text to a column of another
    /// width can change them.
    pub fn agree<'s>(
        &self,
        set: impl Iterator<Item = (&'s Item, usize, usize)>,
        columns: usize,
        next: Option<&Item>,
    ) -> bool {
        let last: BTreeMap<BlockId, (usize, usize)> =
            set.map(|(item, page, column)| (item.id, (page, column))).collect();
        let reach = next.and_then(|next| self.items.iter().position(|i| i.id == next.id)).unwrap_or(self.items.len());
        self.boxes.range(..=reach).all(|(&i, answer)| {
            let mut turned = 0;
            for item in self.items[..i].iter().rev() {
                if let Content::Control(Control::Break { target: PageBreak::Column, .. }) = &item.content {
                    turned += 1;
                } else if let Some(&(page, column)) = last.get(&item.id) {
                    let at = ((page + (column + turned) / columns) as u32, ((column + turned) % columns) as u32);
                    return answer.changes >= CHANGES || self.stays_at(i, at, answer.stays).0 == answer.stays;
                }
            }
            true
        })
    }

    /// Read the columns again, and tell whether an answer changed. The boxes
    /// are answered in reading order. A box that leaves the text moves all
    /// that comes after it, so the later ones start again.
    pub fn read(&mut self, set: &Settled) -> bool {
        let mut last = BTreeMap::new();
        for s in set.placed.slices.iter().filter(|s| !s.floating) {
            last.insert(set.items[s.item].id, (s.page, if s.wide { 0 } else { s.column }));
        }
        let columns = set.styles.page.frames(0, false).len().max(1);
        *self.titles.borrow_mut() = set.placed.titles.clone();
        self.readings += 1;
        if self.readings > READINGS * self.boxes.len() {
            return false;
        }
        let mut changed = false;
        for i in self.boxes.keys().copied().collect::<Vec<_>>() {
            let (page, column) = self.arrival(i, &last, set, columns);
            self.others.part.set(set.placed.parts.contains_key(&page).then_some(page as u32));
            let before = self.boxes[&i];
            let (now, done) = self.stays_at(i, (page as u32, column as u32), before.stays);
            if changed {
                self.boxes.insert(i, Answer { changes: 0, ..before });
            } else if now != before.stays && before.changes < CHANGES {
                self.boxes.insert(i, Answer { stays: now, changes: if done { CHANGES } else { before.changes + 1 } });
                changed = true;
            }
        }
        changed
    }

    /// The page and the column where the text stands when it comes to an item.
    /// A space that does not fit under a title takes both out of a short column.
    fn arrival(&self, i: usize, last: &Places, set: &Settled, columns: usize) -> (usize, usize) {
        let (mut turned, mut space) = (0, self.items[i].skip);
        for item in self.items[..i].iter().rev().filter(|i| !matches!(i.role, Role::Note(_))) {
            match &item.content {
                Content::Control(Control::Break { target: PageBreak::Column, .. }) => turned += 1,
                Content::Control(Control::Skip(amount)) => space += amount,
                Content::Control(Control::Number(_) | Control::EndPart) => (),
                Content::Control(Control::Part(_)) => {
                    let page = set.placed.parts.iter().find(|(_, part)| part.0 == item.id);
                    return (page.map_or(set.pages.end, |(&page, _)| page), 0);
                }
                Content::Control(_) => return (set.pages.end, 0),
                _ => {
                    if let Some(&(page, column)) = last.get(&item.id) {
                        let title = turned == 0 && space > 0. && matches!(item.role, Role::Heading(_));
                        turned += usize::from(title && self.passes(item.id, space, set));
                        return (page + (column + turned) / columns, (column + turned) % columns);
                    }
                }
            }
        }
        (set.pages.start, turned % columns)
    }

    /// Whether a space under a block passes the foot of its column. Titles at
    /// the head of a full column have no better place, so they stay there.
    fn passes(&self, id: BlockId, space: f64, set: &Settled) -> bool {
        let slice = set.placed.slices.iter().rfind(|s| !s.floating && !s.wide && set.items[s.item].id == id);
        slice.is_some_and(|s| {
            let (page, column) = (s.page as u32, s.column as u32);
            let group = set.placed.space.group(page, 0);
            let room = group.available(page, column, false, self.height);
            let short = room < self.height - set.styles.body.text.leading;
            short && s.y + s.depth + space > group.offset(page, column, false) + room + 0.01
        })
    }
}

/// The title right over what follows some items.
fn title(before: &[Item]) -> Option<BlockId> {
    let set = |i: &&Item| !matches!(i.content, Content::Control(_)) && !matches!(i.role, Role::Note(_));
    let last = before.iter().rev().find(set)?;
    (matches!(last.role, Role::Heading(_)) && last.style.keep_next && !last.style.span).then_some(last.id)
}
