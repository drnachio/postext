//! A column measure is known while shaping the book. A floating
//! resource's final edges are known only after its release. On a
//! mirrored sheet even a single-column slot can differ in the last bit.
use super::{Content, Frame, Item, Slice};
use crate::{
    Composer, Rect, Result,
    layout::{
        Plan,
        objects::{self, Measure},
    },
    vdt::Role,
};
use std::collections::BTreeMap;

fn ordinary(item: &Item) -> bool {
    matches!(item.role, Role::Figure | Role::Table)
        && !item.is_strip()
        && !item.style.writing.vertical()
        && matches!(&item.content, Content::Display(d)
            if d.floating.is_some() && matches!(d.frame, None | Some(Frame::Narrow { .. })))
}

pub(in crate::layout::flow) fn frame(frames: &[Rect], s: &Slice, item: &Item) -> Rect {
    let first = frames[s.column];
    if s.floating
        && let Content::Display(d) = &item.content
        && (d.columns > 1 || ordinary(item))
    {
        // Frames follow reading order. Union handles either direction.
        first.union(frames[s.column + d.columns - 1])
    } else {
        first
    }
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
    ) -> Result<bool> {
        let page = &plan.styles.page;
        let mut changed = false;
        for s in proposed {
            let item = &mut items[s.item];
            if s.wide || !ordinary(item) {
                continue;
            }
            let Content::Display(d) = &item.content else { continue };
            let frames = self.frames[usize::from(page.mirror && s.page % 2 == 1)]
                .get_or_insert_with(|| page.frames(s.page, plan.styles.body.rtl));
            let width = frame(frames, s, item).width;
            let prior = self.changed.get(&s.item).copied().unwrap_or_else(|| {
                let column = frames.iter().map(|f| f.width).fold(f64::INFINITY, f64::min);
                Measure::Column(column).slot(d.columns, page.gutter)
            });
            if width == prior {
                continue;
            }
            let Some(key) = &item.anchor else { continue };
            let chapter = &plan.chapters[item.id.chapter];
            let spec = chapter
                .block(item.id.index)
                .and_then(|block| plan.doc.block_resource(block))
                .or_else(|| plan.doc.resource(key).map(|r| r.with_figure_words(chapter.figure_words(r.id()))));
            let Some(spec) = spec else { continue };
            // Reuse the full measurement, including fitted art, the
            // caption and its line breaks, the note and its background.
            let mut pieces = objects::build(plan, worker, item.id, key, &spec, Measure::Slot(width), None)?;
            if let Some(new) = pieces.pop() {
                *item = new;
                self.changed.insert(s.item, width);
                changed = true;
            }
        }
        Ok(changed)
    }
}
