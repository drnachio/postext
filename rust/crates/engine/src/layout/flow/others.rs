//! Objects of a page whose text columns differ in width. Text takes the
//! measure of its column line by line (`turns`). An object is measured for
//! each width, and the column that receives it says which one stands.
use super::{Content, Item, Plan, floats, turns};
use crate::{
    BlockId, Composer, Result, Statistics,
    layout::{Run, Working, measure as measuring},
    runtime::Job,
    vdt::LineRole,
};
use std::{collections::BTreeMap, sync::Arc};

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

/// The lines of a stanza are set together, so no column breaks one again.
fn poem(work: &Working<'_>, id: BlockId) -> bool {
    let record = work.measured.get(id.chapter).and_then(|c| c.get(id.index)?.as_deref());
    record.is_some_and(|m| m.poem.is_some())
}

/// Whether nothing but its column gives the item its measure.
fn follows(work: &Working<'_>, item: &Item) -> bool {
    !item.style.span
        && match &item.content {
            Content::Control(_) | Content::HeadingAnchor(_) => false,
            Content::Text { kind, generated, .. } => {
                !(turns::eligible(&item.role) && *kind == LineRole::Body && generated.is_none() && !poem(work, item.id))
                    && !matches!(item.role, crate::vdt::Role::Note(_))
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

/// Measure the runs that need it for the main column as well.
pub(in crate::layout) fn measure(
    plan: &Plan<'_>,
    worker: &mut Composer,
    runs: &mut [Run],
    work: &Working<'_>,
    job: &mut Job<'_>,
) -> Result<()> {
    if !runs.iter().any(|r| main_column(&r.styles).is_some() && r.items.iter().any(|i| follows(work, i))) {
        return Ok(());
    }
    let plan = Plan { main_measure: true, ..*plan };
    let mut scratch = Working::new(plan.chapters, None);
    scratch.heading_positions.clone_from(&work.heading_positions);
    let wide = measuring::all(&plan, worker, &mut vec![], &mut Statistics::default(), &mut scratch, job)?;
    if wide.len() == runs.len() {
        for (run, wide) in runs.iter_mut().zip(wide) {
            if main_column(&run.styles).is_some() {
                run.wide = wide.items;
            }
        }
    }
    Ok(())
}

type Name = (BlockId, Option<Arc<str>>, usize);

/// The objects of a list, each with a name that keeps when they move.
fn named<'a>(work: &'a Working<'_>, items: Vec<Item>) -> impl Iterator<Item = (Name, Item)> + 'a {
    let mut seen = BTreeMap::<(BlockId, Option<Arc<str>>), usize>::new();
    items.into_iter().filter(|i| follows(work, i)).map(move |item| {
        let n = seen.entry((item.id, item.anchor.clone())).or_default();
        *n += 1;
        ((item.id, item.anchor.clone(), *n), item)
    })
}

/// The objects as the wide column takes them, by their place among the items.
#[derive(Default)]
pub(super) struct Others {
    wide: Vec<bool>,
    items: BTreeMap<usize, Arc<Item>>,
}

impl Others {
    pub fn new(plan: &Plan<'_>, work: &Working<'_>, items: &[Item], wide: Vec<Item>) -> Self {
        let Some(columns) = main_column(plan.styles).filter(|_| !wide.is_empty()) else { return Self::default() };
        let mut found = named(work, wide).collect::<BTreeMap<_, _>>();
        let mut seen = BTreeMap::<(BlockId, Option<Arc<str>>), usize>::new();
        let mut list = BTreeMap::new();
        for (i, item) in items.iter().enumerate().filter(|(_, item)| follows(work, item)) {
            let n = seen.entry((item.id, item.anchor.clone())).or_default();
            *n += 1;
            if let Some(other) = found.remove(&(item.id, item.anchor.clone(), *n))
                && other.role == item.role
            {
                list.insert(i, Arc::new(other));
            }
        }
        Self { wide: columns, items: list }
    }

    /// The item at the measure of a column, unless that is its first one.
    pub fn at(&self, index: usize, column: u32) -> Option<&Arc<Item>> {
        self.items.get(&index).filter(|_| self.wide.get(column as usize) == Some(&true))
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
        self.items.iter().filter(|(_, item)| item.floats().is_some()).map(|(&i, other)| {
            let first = Arc::new(items[i].clone());
            (i, self.wide.iter().map(|&w| if w { other.clone() } else { first.clone() }).collect())
        })
    }
}
