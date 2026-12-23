//! Put selected children into their physical slots. Hidden internal
//! group items contribute no extra paragraph or frame to the VDT.
use super::{Content, Fragment, Geometry, Item, Rect, Slice, Span, append, placed_fragment};
use crate::vdt::ColumnGroup;
use std::sync::Arc;

pub(super) struct Children<'a, 'p> {
    pub plan: &'a Geometry<'p>,
    pub owner: usize,
    pub ids: &'a mut Vec<usize>,
    pub fragments: &'a mut Vec<Fragment>,
    pub groups: Vec<ColumnGroup>,
}

impl Children<'_, '_> {
    pub fn place(&mut self, item: &Item, s: &Slice, body: Rect, span: Span) {
        let Content::Inset(frame) = &item.content else { return };
        let page = &self.plan.styles.page;
        let writing = page.writing;
        let axes = page.page_to_flow(page.trim());
        let mut group = frame.column_group(item.id, writing, body, s.lines.start > 0);
        let first = self.fragments.len();
        for piece in frame.pieces(span) {
            let local = Slice { lines: piece.rows.lines(), y: piece.y, depth: piece.depth, ..*s };
            let child = piece.item;
            let region = group.as_ref().map_or(body, |g| g.columns[piece.column].bounds);
            if let Content::Inset(inner) = &child.content
                && inner.transparent_group()
            {
                let b = writing.physical(region, 0., piece.y, writing.measure(region), piece.depth);
                self.place(child, &local, b, piece.rows);
                continue;
            }
            let mut f = placed_fragment(self.plan, child, &local, region, None, Some(&piece.rows));
            let owner = &self.fragments[self.owner];
            f.parent = Some(self.owner);
            f.column = owner.column;
            let sheet = axes.bounds(owner.bounds).y;
            let root = axes.bounds(f.bounds).y;
            let start = self.fragments.len();
            append(self.plan, child, &local, f, self.ids, self.fragments, Some(&piece.rows));
            if group.is_some() {
                let stack = piece.start + piece.y;
                let shift = (axes.bounds(body).y - sheet) - piece.start;
                // The enclosing child box and the stack have separate
                // translations, including when a whole box moves to the
                // next slot. A direct paragraph has zero nested offset.
                for part in &mut self.fragments[start..] {
                    let nested = axes.bounds(part.bounds).y - root;
                    let mut offset = 0.;
                    for line in Arc::make_mut(&mut part.lines) {
                        if matches!(line.role, crate::vdt::LineRole::Body | crate::vdt::LineRole::Generated) {
                            line.in_column(axes, stack, shift, sheet, nested, offset);
                            offset += line.line.height;
                        }
                    }
                }
            }
            if let Some(g) = &mut group {
                g.columns[piece.column].children.end += self.fragments.len() - start;
            }
        }
        if let Some(mut g) = group {
            let mut start = first;
            for slot in &mut g.columns {
                slot.children = start..start + slot.children.end;
                start = slot.children.end;
            }
            self.groups.push(g);
        }
    }
}
