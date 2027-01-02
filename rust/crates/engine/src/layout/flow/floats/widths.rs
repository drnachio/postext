//! A column measure is known while shaping the book. A floating
//! resource's final edges are known only after its release. On a
//! mirrored sheet even a single-column slot can differ in the last bit.
use super::{Content, Control, Frame, Item, Slice, notes};
use crate::{
    Composer, Rect, Result,
    layout::{
        Plan,
        objects::{self, Measure},
    },
    vdt::{Object, Role},
};
use std::{collections::BTreeMap, sync::Arc};

/// A figure or table at the measure of its slot, which `slots` finds.
pub(in crate::layout::flow) fn ordinary(item: &Item) -> bool {
    matches!(item.role, Role::Figure | Role::Table)
        && !item.is_strip()
        && !item.style.writing.vertical()
        && matches!(&item.content, Content::Display(d)
            if d.floating.is_some() && matches!(d.frame, None | Some(Frame::Narrow { .. })))
}

pub(in crate::layout::flow) fn frame(frames: &[Rect], s: &Slice, item: &Item) -> Rect {
    let first = frames[s.column];
    if s.floating
        && let Some((_, columns)) = item.floats()
        && (columns > 1 || ordinary(item))
    {
        // Frames follow reading order. Union handles either direction.
        first.union(frames[s.column + columns - 1])
    } else {
        first
    }
}

/// The same object at another measure, with its art, the lines of its
/// caption, its note and its background.
fn measured(plan: &Plan<'_>, worker: &mut Composer, item: &Item, width: f64) -> Result<Option<Item>> {
    let Some(key) = &item.anchor else { return Ok(None) };
    let chapter = &plan.chapters[item.id.chapter];
    let spec = chapter
        .block(item.id.index)
        .and_then(|block| plan.doc.block_resource(block))
        .or_else(|| plan.doc.resource(key).map(|r| r.with_figure_words(chapter.figure_words(r.id()))));
    let Some(spec) = spec else { return Ok(None) };
    Ok(objects::build(plan, worker, item.id, key, &spec, Measure::Slot(width), None)?.pop())
}

/// Objects and notes that columns of different widths can receive, at the width of
/// each column. A part page or composed sheet comes last, for notes.
pub(in crate::layout::flow) type Slots = BTreeMap<usize, Vec<Arc<Item>>>;

pub(super) fn slots(
    plan: &Plan<'_>,
    worker: &mut Composer,
    items: &[Item],
    queue: impl Iterator<Item = usize>,
    notes: &[notes::Citation],
) -> Result<Slots> {
    let page = &plan.styles.page;
    let mut slots = Slots::new();
    let mut widths = page.frames(0, plan.styles.body.rtl).iter().map(|f| page.writing.measure(*f)).collect::<Vec<_>>();
    let uneven = page.side.is_some() && page.side_text && widths.iter().any(|w| (w - widths[0]).abs() > 0.5);
    let part = super::super::others::taken(plan.styles, items);
    for i in queue.filter(|_| uneven) {
        let item = &items[i];
        if !ordinary(item) || item.style.span || item.floats().is_none_or(|(_, n)| n > 1) {
            continue;
        }
        let set = widths.iter().map(|w| measured(plan, worker, item, *w)).collect::<Result<Option<Vec<_>>>>()?;
        if let Some(set) = set {
            slots.insert(i, set.into_iter().map(Arc::new).collect());
        }
    }
    let columns = widths.len();
    widths.extend(part);
    for note in notes {
        let i = note.item;
        let Role::Note(key) = &items[i].role else { continue };
        let (measures, sheet) = if let notes::Site::Sheet(leaf) = note.site {
            // A note is measured for its template first. When the sheet
            // fills up, the next page can have narrower text columns.
            let style = match &items[note.at].content {
                Content::Control(Control::Sheets(set)) => &set.pages[leaf].style,
                _ => page,
            };
            let measure = style.writing.measure(style.content_area(0));
            let ordinary = &widths[..columns];
            if ordinary.iter().all(|w| (*w - measure).abs() < 0.01) {
                continue;
            }
            (ordinary, true)
        } else if uneven || part.is_some() {
            (widths.as_slice(), false)
        } else {
            continue;
        };
        let mut set: Vec<Arc<Item>> = Vec::with_capacity(measures.len() + usize::from(sheet));
        for (c, &w) in measures.iter().enumerate() {
            if c > 0 && w == measures[c - 1] {
                set.push(set[c - 1].clone());
            } else {
                let part = crate::layout::measure::note(plan, worker, key, note.owner, (w, w), None, None)?;
                let Some(part) = part else { break };
                set.push(Arc::new(part));
            }
        }
        if set.len() == measures.len() {
            if sheet {
                set.push(Arc::new(items[i].clone()));
            }
            slots.insert(i, set);
        }
    }
    Ok(slots)
}

/// The size at which each floating figure and table is set now, and its
/// chapter.
pub(in crate::layout::flow) fn sizes(items: &[Item]) -> Vec<(usize, Option<[f64; 2]>)> {
    let size = |item: &Item| match &item.content {
        Content::Display(d) if d.floating.is_some() => {
            let width = match d.object.as_deref()? {
                Object::Image(image) => image.bounds.width,
                Object::Table(table) => table.bounds.width,
                Object::Vector { bounds, .. } => bounds.width,
                _ => 0.,
            };
            Some([width, d.depth])
        }
        _ => None,
    };
    items.iter().map(|item| (item.id.chapter, size(item))).collect()
}

#[derive(Default)]
pub(in crate::layout::flow) struct Widths {
    frames: [Option<Vec<Rect>>; 2],
    changed: BTreeMap<usize, f64>,
}

impl Widths {
    pub(in crate::layout::flow) fn fit(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        items: &mut [Item],
        proposed: &[Slice],
        slots: &Slots,
    ) -> Result<bool> {
        let page = &plan.styles.page;
        let mut changed = false;
        for s in proposed {
            let item = &mut items[s.item];
            if s.wide || s.lines.start > 0 || !ordinary(item) || slots.contains_key(&s.item) {
                continue;
            }
            let Content::Display(d) = &item.content else { continue };
            let frames = self.frames[usize::from(page.mirror && !page.recto(s.page))]
                .get_or_insert_with(|| page.frames(s.page, plan.styles.body.rtl));
            let width = frame(frames, s, item).width;
            let prior = self.changed.get(&s.item).copied().unwrap_or_else(|| {
                let column = frames.iter().map(|f| f.width).fold(f64::INFINITY, f64::min);
                Measure::Column(column).slot(d.columns, page.gutter)
            });
            if width == prior {
                continue;
            }
            if let Some(new) = measured(plan, worker, item, width)? {
                *item = new;
                self.changed.insert(s.item, width);
                changed = true;
            }
        }
        Ok(changed)
    }
}
