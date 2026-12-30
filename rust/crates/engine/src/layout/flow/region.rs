//! Prove that a changed line count is confined by two hard boundaries.
//! Use the normal solver so that spacing, grid and keep rules stay identical.
use super::{Content, FIT_EPS, Geometry, Item, LineRole, Page, PageBreak, Result, Role, fragment, placement};
use crate::{
    BlockId, BlockKind, Snapshot,
    layout::Measured,
    runtime::Job,
    vdt::{Influence, Object},
};
use std::sync::Arc;

/// Page replacements and changed locations in the edited chapter only.
pub(in crate::layout) struct Region {
    pub pages: Vec<Page>,
    pub locations: Vec<(usize, Arc<[crate::vdt::Location]>)>,
    pub reused: usize,
}

pub(in crate::layout) fn region(
    old: &Snapshot,
    id: BlockId,
    measured: &Measured,
    job: &Job<'_>,
) -> Result<Option<Region>> {
    if let Some(page) = isolated_page(old, id, measured, job)? {
        let reused = page
            .fragments
            .iter()
            .filter(|f| f.block != id && f.first_line == 0 && old.entry(f.block).is_some_and(|e| e.measured.is_some()))
            .count();
        return Ok(Some(Region { pages: vec![page], locations: Vec::new(), reused }));
    }
    super::rejoin::attempt(old, id, measured, job)
}

/// The words on a picture are set after the page, from the corner of the
/// picture and for its size. The page made again takes them from the page
/// before if each picture with words is the same, here or further up or down.
fn labelled(before: &Page, mut page: Page) -> Option<Page> {
    let image = |f: &crate::vdt::Fragment| match f.object.as_deref() {
        Some(Object::Image(image)) => Some(image.clone()),
        _ => None,
    };
    for (i, prior) in before.fragments.iter().enumerate() {
        let Some(words) = image(prior).filter(|p| p.labels.is_some()) else { continue };
        let now = page.fragments.get(i)?;
        let mut kept = image(now)?;
        let place = std::mem::replace(&mut kept.bounds.y, words.bounds.y);
        kept.labels = words.labels.clone();
        if kept != words || now.transform != prior.transform {
            return None;
        }
        kept.bounds.y = place;
        Arc::make_mut(&mut page.fragments)[i].object = Some(Arc::new(Object::Image(kept)));
    }
    Some(page)
}

fn isolated_page(old: &Snapshot, id: BlockId, measured: &Measured, job: &Job<'_>) -> Result<Option<Page>> {
    let &[loc] = old.locations(id) else { return Ok(None) };
    let Some(page) = old.page(loc.page) else { return Ok(None) };
    if let Some(sheet) = &page.composed {
        let Some(crate::layout::SheetPlan::Isolated(plan)) = old.sheets.get(&sheet.first) else { return Ok(None) };
        return Ok(plan.repeat(old, page, id, measured, job)?.and_then(|new| labelled(page, new)));
    }
    if page.columns.len() != 1 {
        return Ok(None);
    }
    let Some(chapter) = old.chapter(id.chapter) else { return Ok(None) };
    let hard =
        |n| chapter.block(n).is_some_and(|b| matches!(&b.kind, BlockKind::Directive(name) if &**name=="pagebreak"));
    let first = page.fragments[0].block.index;
    let end = first + page.fragments.len();
    let starts = if first == 0 { id.chapter == 0 } else { hard(first - 1) };
    let ends = hard(end) || (end == chapter.len() && id.chapter + 1 == old.document().chapter_count());
    if !starts || !ends || old.diagnostics.on_page(loc.page) {
        return Ok(None);
    }
    let mut items = Vec::with_capacity(page.fragments.len());
    for (i, f) in page.fragments.iter().enumerate() {
        let target = BlockId { chapter: id.chapter, index: first + i };
        if target != f.block
            || f.role != Role::Paragraph
            || f.object.is_some()
            || f.first_line != 0
            || !f.last
            || old.locations(target).len() != 1
            || f.lines.iter().any(|l| l.role != LineRole::Body)
        {
            return Ok(None);
        }
        let Some(entry) = old.entry(target) else { return Ok(None) };
        let Some(record) = entry.measured.as_deref() else { return Ok(None) };
        let record = if target == id { measured } else { record };
        // A stanza is measured with its poem, whose style is not its own.
        if record.poem.is_some()
            || entry.influence != Influence::Free
            || record.style.span
            || record.style.break_before != PageBreak::Auto
        {
            return Ok(None);
        }
        items.push(Item {
            skip: 0.,
            id: target,
            role: Role::Paragraph,
            anchor: f.anchor.clone(),
            style: record.style.clone(),
            content: Content::Text {
                paragraph: record.paragraph.clone(),
                kind: LineRole::Body,
                marker: None,
                generated: None,
            },
        });
    }
    one_column(old, page, &items, job)
}

/// Repeat the ordinary solver on a column bounded by hard breaks. A split
/// can change the number of fragments as well as their depths.
pub(super) fn one_column(old: &Snapshot, page: &Page, items: &[Item], job: &Job<'_>) -> Result<Option<Page>> {
    let [column] = page.columns.as_ref() else { return Ok(None) };
    let plan = Geometry {
        start: 0,
        chapters: &[],
        exercises: None,
        rows: super::RowOrigin::Paragraph,
        styles: old.styles(),
        max_pages: usize::MAX,
        levers: &super::stretch::NONE,
        joint: super::Joint::WHOLE,
        left: None,
    };
    let placement = placement(&plan, items, job)?;
    if placement.slices.len() != items.len() {
        return Ok(None);
    }
    let mut position = super::bands::Position::default();
    let depth = plan.styles.page.writing.depth(column.bounds);
    let mut fragments = Vec::with_capacity(items.len());
    for (index, s) in placement.slices.iter().enumerate() {
        if s.item != index
            || s.page != 0
            || s.column != 0
            || s.lines != (0..items[index].lines())
            || s.y + s.depth > plan.styles.page.writing.depth(column.bounds) + FIT_EPS
        {
            return Ok(None);
        }
        let placed = position.place(depth, 0., plan.styles.body.text.leading, s, items[index].boxed());
        fragments.push(fragment(&plan, &items[index], &placed, column.bounds));
    }
    let mut page = page.clone();
    let column = &mut Arc::make_mut(&mut page.columns)[0];
    column.used = position.used(depth);
    if column.fragments.len() != fragments.len() {
        column.fragments = (0..fragments.len()).collect();
    }
    page.fragments = fragments.into();
    Ok(Some(page))
}
