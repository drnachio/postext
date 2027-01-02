//! Objects of a page whose text columns differ in width. Text takes the
//! measure of its column line by line (`turns`). An object is measured for
//! each width, and the column that receives it says which one stands.
use super::{Content, Control, Item, Plan, Settled, floats, turns};
use crate::{
    BlockId, Composer, Result, Statistics,
    layout::{Run, Working, measure as measuring},
    runtime::Job,
    vdt::LineRole,
};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The wide column, when the columns of the page differ and all take text. A
/// side column can be wider than the main one.
pub(super) fn main_column(styles: &crate::Styles) -> Option<Vec<bool>> {
    let page = &styles.page;
    if page.side.is_none() || !page.side_text {
        return None;
    }
    let frames = page.frames(0, styles.body.rtl);
    let widths = frames.iter().map(|f| page.writing.measure(*f)).collect::<Vec<_>>();
    let least = widths.iter().copied().fold(f64::INFINITY, f64::min);
    let wide = widths.iter().map(|w| w - least > 0.5).collect::<Vec<_>>();
    wide.contains(&true).then_some(wide)
}

/// The measure of a part page that text goes on in, when no break follows it
/// and the columns have another.
pub(super) fn parted(styles: &crate::Styles, items: &[Item]) -> Option<f64> {
    if styles.settings["parts"]["breakAfter"]["enabled"] != false {
        return None;
    }
    let sheet = items.iter().find_map(opens)?;
    differing(styles, sheet)
}

fn opens(item: &Item) -> Option<&Arc<crate::PageStyle>> {
    match &item.content {
        Content::Control(Control::Part(sheet)) => Some(sheet),
        _ => None,
    }
}

/// The measure of a part page that text stands in. What it cannot hold goes
/// on in the columns.
fn written(styles: &crate::Styles, items: &[Item]) -> Option<f64> {
    let sheet = items
        .windows(2)
        .find_map(|w| opens(&w[0]).filter(|_| !matches!(w[1].content, Content::Control(Control::EndPart))))?;
    differing(styles, sheet)
}

/// The measure of the part pages that paragraphs and notes stand in.
pub(super) fn taken(styles: &crate::Styles, items: &[Item]) -> Option<f64> {
    parted(styles, items).or_else(|| written(styles, items))
}

/// The sheet of the part pages with a measure of their own.
pub(super) fn sheet<'a>(styles: &crate::Styles, items: &'a [Item]) -> Option<&'a crate::PageStyle> {
    let sheet = items.iter().find_map(opens)?;
    differing(styles, sheet).map(|_| sheet.as_ref())
}

/// The measure of a sheet, unless every column has it.
fn differing(styles: &crate::Styles, sheet: &crate::PageStyle) -> Option<f64> {
    let measure = sheet.writing.measure(sheet.content_area(0));
    let page = &styles.page;
    let frames = page.frames(0, styles.body.rtl);
    frames.iter().any(|f| (page.writing.measure(*f) - measure).abs() > 0.5).then_some(measure)
}

/// The lines of a stanza are set together, so no column breaks one again.
fn poem(work: &Working<'_>, id: BlockId) -> bool {
    let record = work.measured.get(id.chapter).and_then(|c| c.get(id.index)?.as_deref());
    record.is_some_and(|m| m.poem.is_some())
}

/// Whether the notes stand in the text, after its end.
fn ending(styles: &crate::Styles) -> bool {
    styles.settings["footnotes"]["placement"] == "chapterEnd"
}

/// Whether nothing but its column gives the item its measure. A note at the
/// foot of a page is not in the text.
fn follows(work: &Working<'_>, item: &Item, ending: bool) -> bool {
    !item.style.span
        && match &item.content {
            Content::Control(_) | Content::HeadingAnchor(_) => false,
            Content::Text { .. } if turns::generated_note(item).is_some_and(|(g, _)| g.code.is_none()) => false,
            Content::Text { kind, generated, .. } => {
                !(turns::eligible(&item.role) && *kind == LineRole::Body && generated.is_none() && !poem(work, item.id))
                    && (ending || !matches!(item.role, crate::vdt::Role::Note(_)))
            }
            Content::Display(d) => {
                !d.aside && (d.floating.is_none() || d.columns == 1 && !floats::widths::ordinary(item))
            }
            Content::Inset(frame) => {
                frame.aside.is_none() && frame.pin.is_none() && frame.floating.is_none_or(|p| p.columns == 1)
            }
            Content::Designed(_) => true,
        }
}

/// Whether the page of a part may not hold the objects in its text. The rest
/// of a box goes on in the columns.
fn crowded(work: &Working<'_>, run: &Run) -> bool {
    if written(&run.styles, &run.items).is_none() {
        return false;
    }
    let (mut depth, mut room, mut boxed) = (0., f64::INFINITY, false);
    for item in &run.items {
        match &item.content {
            Content::Control(Control::Part(sheet)) => {
                // The title and the notes take some of the page.
                room = sheet.writing.depth(sheet.content_area(0)) / 2.;
                (depth, boxed) = (0., false);
            }
            Content::Control(Control::EndPart) => room = f64::INFINITY,
            _ if room.is_finite() => {
                depth += item.style.before + item.height() * item.lines() as f64 + item.style.after;
                let object = follows(work, item, false);
                boxed |= object;
                // One that floats never stands on this page.
                if boxed && depth > room || object && item.floats().is_some() {
                    return true;
                }
            }
            _ => (),
        }
    }
    false
}

/// Measure the runs that need it for the main column, or for their part
/// pages, as well.
pub(in crate::layout) fn measure(
    plan: &Plan<'_>,
    worker: &mut Composer,
    runs: &mut [Run],
    work: &Working<'_>,
    job: &mut Job<'_>,
) -> Result<()> {
    let deep = runs.iter().map(|r| crowded(work, r)).collect::<Vec<_>>();
    let differs = |r: &Run| main_column(&r.styles).is_some() || parted(&r.styles, &r.items).is_some();
    let asks = |r: &Run| differs(r) && r.items.iter().any(|i| follows(work, i, ending(&r.styles)));
    if !deep.contains(&true) && !runs.iter().any(asks) {
        return Ok(());
    }
    let plan = Plan { main_measure: true, ..*plan };
    let mut scratch = Working::new(plan.chapters, None);
    scratch.heading_positions.clone_from(&work.heading_positions);
    let wide = measuring::all(&plan, worker, &mut vec![], &mut Statistics::default(), &mut scratch, job)?;
    if wide.len() == runs.len() {
        for ((run, wide), &deep) in runs.iter_mut().zip(wide).zip(&deep) {
            if deep || differs(run) {
                run.wide = wide.items;
            }
        }
    }
    // The first list holds the part page when the columns are alike.
    let both = runs
        .iter()
        .zip(&deep)
        .map(|(r, &deep)| main_column(&r.styles).is_some() && (deep || parted(&r.styles, &r.items).is_some()))
        .collect::<Vec<_>>();
    if both.contains(&true) {
        let plan = Plan { part_measure: true, ..plan };
        let own = measuring::all(&plan, worker, &mut vec![], &mut Statistics::default(), &mut scratch, job)?;
        if own.len() == runs.len() {
            for ((run, own), _) in runs.iter_mut().zip(own).zip(both).filter(|(_, both)| *both) {
                run.parted = own.items;
            }
        }
    }
    for (run, _) in runs.iter_mut().zip(deep).filter(|(_, deep)| *deep) {
        loosen(work, run);
    }
    Ok(())
}

/// A box in a part that no column holds whole breaks wherever it stands.
fn loosen(work: &Working<'_>, run: &mut Run) {
    let page = &run.styles.page;
    let room = page.writing.depth(page.content_area(0));
    let ending = ending(&run.styles);
    let tall = |i: &Item| matches!(&i.content, Content::Inset(f) if f.keep) && i.height() > room;
    let mut names = BTreeSet::new();
    for list in [&run.wide, &run.parted] {
        names.extend(named(work, list.iter().cloned(), ending).filter(|(_, i)| tall(i)).map(|(name, _)| name));
    }
    if names.is_empty() {
        return;
    }
    let mut seen = BTreeMap::new();
    let mut part = false;
    for item in &mut run.items {
        match &item.content {
            Content::Control(Control::Part(_)) => part = true,
            Content::Control(Control::EndPart) => part = false,
            _ => (),
        }
        if !follows(work, item, ending) {
            continue;
        }
        let name = next_name(&mut seen, item);
        if part
            && names.contains(&name)
            && let Content::Inset(frame) = &mut item.content
        {
            Arc::make_mut(frame).keep = false;
        }
    }
}

/// A stanza keeps its original breaks across a column boundary, even
/// into the margin. Rebreak only when a line would leave the trim.
pub(super) fn off_sheet(set: &Settled) -> impl Iterator<Item = BlockId> + '_ {
    let rests = set.placed.slices.iter().filter(|s| !s.floating && s.lines.start > 0);
    rests.filter_map(|s| {
        let item = set.placed.shown(&set.items, s);
        let (Some(measure), Content::Text { paragraph, .. }) = (item.style.poem, &item.content) else { return None };
        let page = set.placed.parts.get(&s.page).map_or(&set.styles.page, |(_, sheet)| sheet);
        let frame = *page.slots(s.page, set.styles.body.rtl).get(s.column)?;
        let start = if item.style.rtl { frame.right() - measure } else { frame.x };
        let trim = page.trim();
        let leaves = |l: &Arc<crate::Line>| {
            let bounds = crate::Rect::new(start + l.offset, 0., l.natural, l.height);
            let paint = crate::PlacedLine::new(bounds, l.clone(), LineRole::Body).paint_bounds();
            paint.x < trim.x - 0.5 || paint.right() > trim.right() + 0.5
        };
        (!page.writing.vertical() && paragraph.lines[s.lines.clone()].iter().any(leaves)).then_some(item.id)
    })
}

type Name = (BlockId, Option<Arc<str>>, usize);
type Seen = BTreeMap<(BlockId, Option<Arc<str>>), usize>;

fn next_name(seen: &mut Seen, item: &Item) -> Name {
    let n = seen.entry((item.id, item.anchor.clone())).or_default();
    *n += 1;
    (item.id, item.anchor.clone(), *n)
}

/// The objects of a list, each with a name that keeps when they move.
fn named<'a>(
    work: &'a Working<'_>,
    items: impl IntoIterator<Item = Item> + 'a,
    ending: bool,
) -> impl Iterator<Item = (Name, Item)> + 'a {
    let mut seen = Seen::new();
    items.into_iter().filter(move |i| follows(work, i, ending)).map(move |item| (next_name(&mut seen, &item), item))
}

/// The objects as the wide column or a part page takes them, by their place among the items.
#[derive(Default)]
pub(super) struct Others {
    wide: Vec<bool>,
    /// The part page that is open, when text goes on in it.
    pub part: Cell<Option<u32>>,
    items: BTreeMap<usize, Arc<Item>>,
    /// The same at the measure of the part page, where it is a third one.
    /// What stands in a part has that of its page already. These are for the
    /// columns that its rest goes on in.
    parted: BTreeMap<usize, Arc<Item>>,
    inside: BTreeSet<usize>,
}

impl Others {
    pub fn new(plan: &Plan<'_>, work: &Working<'_>, items: &[Item], wide: Vec<Item>, parted: Vec<Item>) -> Self {
        if wide.is_empty() {
            return Self::default();
        }
        let columns = main_column(plan.styles).unwrap_or_default();
        let ending = ending(plan.styles);
        let mut found = named(work, wide, ending).collect::<BTreeMap<_, _>>();
        let mut own = named(work, parted, ending).collect::<BTreeMap<_, _>>();
        let mut seen = Seen::new();
        let (mut list, mut parted) = (BTreeMap::new(), BTreeMap::new());
        // What floats stands after the text in the list.
        let mut parts = BTreeMap::new();
        let mut open = None;
        for item in items {
            match &item.content {
                Content::Control(Control::Part(_)) => open = Some(item.id),
                Content::Control(Control::EndPart) => parts.extend(open.take().map(|from| (from, item.id))),
                _ => (),
            }
        }
        let mut inside = BTreeSet::new();
        for (i, item) in items.iter().enumerate().filter(|(_, item)| follows(work, item, ending)) {
            if parts.range(..=item.id).next_back().is_some_and(|(_, end)| item.id < *end) {
                inside.insert(i);
            }
            let name = next_name(&mut seen, item);
            for (found, list) in [(&mut found, &mut list), (&mut own, &mut parted)] {
                if let Some(other) = found.remove(&name).filter(|o| o.role == item.role) {
                    list.insert(i, Arc::new(other));
                }
            }
        }
        Self { wide: columns, part: Cell::new(None), items: list, parted, inside }
    }

    /// The columns break these stanzas again, as they do a paragraph.
    pub fn turn_poems(&mut self, items: &mut [Item], turned: &BTreeSet<BlockId>) {
        for (i, item) in items.iter_mut().enumerate().filter(|(_, item)| turned.contains(&item.id)) {
            Arc::make_mut(&mut item.style).poem = None;
            self.items.remove(&i);
            self.parted.remove(&i);
        }
    }

    /// The item at the measure of a column of a page, unless that is its
    /// first one.
    pub fn at(&self, index: usize, (page, column): (u32, u32)) -> Option<&Arc<Item>> {
        self.choice(index, (page, column)).and_then(|own| self.set(index, own))
    }

    /// Which of the other measures a column of a page gives an item.
    pub fn choice(&self, index: usize, (page, column): (u32, u32)) -> Option<bool> {
        let part = self.part.get() == Some(page);
        let main = self.wide.get(column as usize) == Some(&true);
        if self.inside.contains(&index) { (!part).then_some(!main) } else { (part || main).then_some(part) }
    }

    /// The item from the first list, or from the second if it is there.
    pub fn set(&self, index: usize, part: bool) -> Option<&Arc<Item>> {
        self.parted.get(&index).filter(|_| part).or_else(|| self.items.get(&index))
    }

    pub fn wide(&self, index: usize) -> Option<&Arc<Item>> {
        self.items.get(&index)
    }

    /// The blocks with words in the objects that have more than one measure.
    /// Their place depends on the lines of each.
    pub fn words(&self, items: &[Item], mut tell: impl FnMut(BlockId)) {
        fn visit(item: &Item, tell: &mut impl FnMut(BlockId)) {
            match &item.content {
                Content::Inset(frame) => frame.items().for_each(|child| visit(child, tell)),
                Content::Text { .. } => tell(item.id),
                _ => (),
            }
        }
        self.items.keys().chain(self.parted.keys()).for_each(|&i| visit(&items[i], &mut tell));
    }

    /// Whether lines may run beside some object in the wide column.
    pub fn beside(&self) -> bool {
        self.items.values().any(|i| i.wrap().is_some())
    }

    /// The floating objects at the measure of each of `columns`.
    pub fn floated(&self, items: &[Item], columns: usize) -> impl Iterator<Item = (usize, Vec<Arc<Item>>)> {
        let alike = self.wide.is_empty();
        let list = self.items.iter().filter(move |(i, _)| !alike || self.inside.contains(i));
        list.filter(|(_, item)| item.floats().is_some()).map(move |(&i, other)| {
            if alike {
                return (i, vec![other.clone(); columns]);
            }
            let own = self.parted.get(&i).filter(|_| self.inside.contains(&i));
            let first = own.cloned().unwrap_or_else(|| Arc::new(items[i].clone()));
            (i, self.wide.iter().map(|&w| if w { other.clone() } else { first.clone() }).collect())
        })
    }
}
