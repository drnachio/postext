//! Objects of a page whose text columns differ in width. Text takes the
//! measure of its column line by line (`turns`). An object is measured for
//! each width, and the column that receives it says which one stands.
use super::{Content, Control, Item, Plan, floats, turns};
use crate::{
    BlockId, Composer, Result, Statistics,
    layout::{Run, Working, measure as measuring},
    runtime::Job,
    vdt::LineRole,
};
use std::{cell::Cell, collections::BTreeMap, sync::Arc};

/// The main column, when the columns of the page differ and all take text.
pub(super) fn main_column(styles: &crate::Styles) -> Option<Vec<bool>> {
    let page = &styles.page;
    if page.side.is_none() || !page.side_text {
        return None;
    }
    let frames = page.frames(0, styles.body.rtl);
    let widths = frames.iter().map(|f| page.writing.measure(*f)).collect::<Vec<_>>();
    let least = widths.iter().copied().fold(f64::INFINITY, f64::min);
    let wide = widths.iter().map(|w| w - least > 0.5).collect::<Vec<_>>();
    // Without a wide main column the first measurement already fits.
    wide.first().copied().filter(|&w| w).map(|_| wide)
}

/// The measure of a part page that text goes on in, when no break follows it
/// and the columns have another.
pub(super) fn parted(styles: &crate::Styles, items: &[Item]) -> Option<f64> {
    if styles.settings["parts"]["breakAfter"]["enabled"] != false {
        return None;
    }
    let sheet = items.iter().find_map(|i| match &i.content {
        Content::Control(Control::Part(sheet)) => Some(sheet),
        _ => None,
    })?;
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

/// Measure the runs that need it for the main column, or for their part
/// pages, as well.
pub(in crate::layout) fn measure(
    plan: &Plan<'_>,
    worker: &mut Composer,
    runs: &mut [Run],
    work: &Working<'_>,
    job: &mut Job<'_>,
) -> Result<()> {
    let differs = |r: &Run| main_column(&r.styles).is_some() || parted(&r.styles, &r.items).is_some();
    if !runs.iter().any(|r| differs(r) && r.items.iter().any(|i| follows(work, i, ending(&r.styles)))) {
        return Ok(());
    }
    let plan = Plan { main_measure: true, ..*plan };
    let mut scratch = Working::new(plan.chapters, None);
    scratch.heading_positions.clone_from(&work.heading_positions);
    let wide = measuring::all(&plan, worker, &mut vec![], &mut Statistics::default(), &mut scratch, job)?;
    if wide.len() == runs.len() {
        for (run, wide) in runs.iter_mut().zip(wide) {
            if differs(run) {
                run.wide = wide.items;
            }
        }
    }
    Ok(())
}

type Name = (BlockId, Option<Arc<str>>, usize);

/// The objects of a list, each with a name that keeps when they move.
fn named<'a>(work: &'a Working<'_>, items: Vec<Item>, ending: bool) -> impl Iterator<Item = (Name, Item)> + 'a {
    let mut seen = BTreeMap::<(BlockId, Option<Arc<str>>), usize>::new();
    items.into_iter().filter(move |i| follows(work, i, ending)).map(move |item| {
        let n = seen.entry((item.id, item.anchor.clone())).or_default();
        *n += 1;
        ((item.id, item.anchor.clone(), *n), item)
    })
}

/// The objects as the wide column or a part page takes them, by their place among the items.
#[derive(Default)]
pub(super) struct Others {
    wide: Vec<bool>,
    /// The part page that is open, when text goes on in it.
    pub part: Cell<Option<u32>>,
    items: BTreeMap<usize, Arc<Item>>,
}

impl Others {
    pub fn new(plan: &Plan<'_>, work: &Working<'_>, items: &[Item], wide: Vec<Item>) -> Self {
        if wide.is_empty() {
            return Self::default();
        }
        let columns = main_column(plan.styles).unwrap_or_default();
        let ending = ending(plan.styles);
        let mut found = named(work, wide, ending).collect::<BTreeMap<_, _>>();
        let mut seen = BTreeMap::<(BlockId, Option<Arc<str>>), usize>::new();
        let mut list = BTreeMap::new();
        for (i, item) in items.iter().enumerate().filter(|(_, item)| follows(work, item, ending)) {
            let n = seen.entry((item.id, item.anchor.clone())).or_default();
            *n += 1;
            if let Some(other) = found.remove(&(item.id, item.anchor.clone(), *n))
                && other.role == item.role
            {
                list.insert(i, Arc::new(other));
            }
        }
        Self { wide: columns, part: Cell::new(None), items: list }
    }

    /// The item at the measure of a column of a page, unless that is its
    /// first one.
    pub fn at(&self, index: usize, (page, column): (u32, u32)) -> Option<&Arc<Item>> {
        let differs = || self.part.get() == Some(page) || self.wide.get(column as usize) == Some(&true);
        self.items.get(&index).filter(|_| differs())
    }

    pub fn wide(&self, index: usize) -> Option<&Arc<Item>> {
        self.items.get(&index)
    }

    /// Whether lines may run beside some object in the wide column.
    pub fn beside(&self) -> bool {
        self.items.values().any(|i| i.wrap().is_some())
    }

    /// The floating objects at the measure of each column.
    pub fn floated(&self, items: &[Item]) -> impl Iterator<Item = (usize, Vec<Arc<Item>>)> {
        let list = self.items.iter().filter(|_| !self.wide.is_empty());
        list.filter(|(_, item)| item.floats().is_some()).map(|(&i, other)| {
            let first = Arc::new(items[i].clone());
            (i, self.wide.iter().map(|&w| if w { other.clone() } else { first.clone() }).collect())
        })
    }
}
