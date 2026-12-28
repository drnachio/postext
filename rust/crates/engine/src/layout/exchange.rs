//! Expanded block numbers for 1.x interchange. A chapter keeps only
//! the changes in the relation between authored and expanded indices.
use super::{BodyBlock, Outline};
use crate::{BlockId, BlockKind, Document, Fragment, Inline, ParsedChapter, vdt::Role};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Default, Debug, PartialEq)]
pub(crate) struct Exchange {
    // Source index, corresponding content index. Between two bases
    // both indices advance at the same rate.
    bases: Vec<(usize, usize)>,
    inner: Vec<usize>,
    inserted: BTreeMap<Arc<str>, usize>,
    notes: BTreeMap<usize, usize>,
    lists: BTreeMap<usize, usize>,
    /// The notes set at the end of the chapter.
    ends: BTreeMap<Arc<str>, usize>,
    /// The definitions of those notes, in order.
    gathered: Vec<usize>,
    /// The block that cites a floated object before the object is declared.
    citing: BTreeMap<usize, usize>,
    /// The first and the last block of every composed page.
    pages: Vec<(usize, usize)>,
}

impl Exchange {
    pub(crate) fn ordinal(&self, f: &Fragment) -> usize {
        if let Some(g) = &f.generated
            && !f.is_listed()
            && let Some(&i) = self.lists.get(&g.ordinal)
        {
            return i;
        }
        if let Role::Note(key) = &f.role
            && let Some(&i) = self.ends.get(key)
        {
            return i;
        }
        let index = self.home(f);
        if f.object.is_some()
            && let Some(key) = &f.anchor
            && let Some(&i) = self.inserted.get(key)
        {
            return i;
        }
        if let Some(&i) = self.notes.get(&index) {
            return i;
        }
        let inside = (matches!(f.role, Role::Code) || f.object.is_some()) && self.inner.binary_search(&index).is_ok();
        self.place(index) + usize::from(inside)
    }

    /// The number of a block of the source, a fence too.
    pub fn place(&self, index: usize) -> usize {
        let n = self.bases.partition_point(|&(start, _)| start <= index);
        let (start, visible) = if n == 0 { (0, 0) } else { self.bases[n - 1] };
        visible + (index - start)
    }

    /// The block that a fragment counts with. A floated object is asked for
    /// where the text first names it, or where the composed page ends that
    /// names it in a frame.
    pub fn home(&self, f: &Fragment) -> usize {
        let index = f.block.index;
        if !f.floating || f.object.is_none() || f.generated.is_some() {
            return index;
        }
        let index = self.citing.get(&index).copied().unwrap_or(index);
        // Its note stands after the page, though it is written in it.
        if self.gathered.binary_search(&index).is_ok() {
            return index;
        }
        let page = self.pages.partition_point(|&(first, _)| first <= index).checked_sub(1).map(|i| self.pages[i].1);
        page.filter(|&last| index < last).unwrap_or(index)
    }

    fn record(&mut self, index: usize, cursor: usize) {
        let (start, visible) = self.bases.last().copied().unwrap_or_default();
        if cursor != visible + (index - start) {
            self.bases.push((index, cursor));
        }
    }

    /// The notes that are due, between the two ends of their container.
    fn endnotes(&mut self, due: &mut Vec<Arc<str>>, cursor: &mut usize) {
        if due.is_empty() {
            return;
        }
        *cursor += 1;
        for key in due.drain(..) {
            self.ends.insert(key, *cursor);
            *cursor += 1;
        }
        *cursor += 1;
    }

    #[cfg(feature = "csl")]
    fn list(&mut self, outline: &Outline, id: BlockId, before: bool, cursor: &mut usize) {
        if let Some(list) = outline.citation_pages.as_ref().and_then(|c| c.lists.get(&(id, before))) {
            *cursor += 1;
            for row in list {
                self.lists.insert(row.ordinal, *cursor);
                *cursor += 1;
            }
            *cursor += 1;
        }
    }

    pub(super) fn build(
        doc: &Document,
        chapter: &ParsedChapter,
        outline: &Outline,
        flow_columns: bool,
    ) -> Option<Arc<Self>> {
        let mut order = Self::default();
        let mut cursor = 0;
        let mut boxes = 0usize;
        let mut columns = 0usize;
        let mut calls = BTreeMap::new();
        let mut definitions = vec![];
        let mut due: Vec<Arc<str>> = vec![];
        let spans_page = |key: &str| {
            doc.resource(key).is_some_and(|r| {
                let p = r.placement_in(doc);
                p.inline() && p.get("span") == "page"
            })
        };
        for (i, step) in outline.body(chapter) {
            let b = match step {
                BodyBlock::Picture(key) => {
                    let wrapped = usize::from(boxes == 0 && columns == 0 && spans_page(key));
                    order.inserted.insert(key.clone(), cursor + wrapped);
                    cursor += 1 + 2 * wrapped;
                    continue;
                }
                BodyBlock::Authored(b) => b,
            };
            if matches!(b.kind, BlockKind::Heading(1)) {
                order.endnotes(&mut due, &mut cursor);
            }
            #[cfg(feature = "csl")]
            order.list(outline, BlockId { chapter: chapter.number, index: i }, true, &mut cursor);
            if let Some(key) = &b.footnote {
                definitions.push((i, key));
                continue;
            }
            #[cfg(feature = "csl")]
            if outline.citation_pages.is_some()
                && matches!(&b.kind,BlockKind::Directive(name) if matches!(name.as_ref(),"references"|"bibliography"))
            {
                continue;
            }
            let mut wrap = false;
            let mut closes = false;
            let mut outer_group = false;
            match &b.kind {
                BlockKind::Begin(k) if k.as_ref() == "composedPage" => order.pages.push((i, i)),
                BlockKind::End(k) if k.as_ref() == "composedPage" => {
                    if let Some(page) = order.pages.last_mut() {
                        page.1 = i;
                    }
                }
                _ => (),
            }
            match &b.kind {
                BlockKind::Begin(k) if matches!(k.as_ref(), "callout" | "composedPage") => boxes += 1,
                BlockKind::End(k) if matches!(k.as_ref(), "callout" | "composedPage") => {
                    if let Some((ordinal, _)) = outline.closing_statement(BlockId { chapter: chapter.number, index: i })
                    {
                        order.lists.insert(ordinal, cursor);
                        cursor += 1;
                    }
                    boxes = boxes.saturating_sub(1)
                }
                BlockKind::Begin(k) if k.as_ref() == "columns" && flow_columns && (boxes == 0 || columns > 0) => {
                    if columns == 0 {
                        outer_group = true;
                        cursor += 1;
                    }
                    columns += 1;
                }
                BlockKind::End(k) if k.as_ref() == "columns" && columns > 0 => {
                    columns -= 1;
                    closes = columns == 0;
                }
                BlockKind::Code(_) => wrap = true,
                BlockKind::Resource(key) if boxes == 0 && columns == 0 => wrap = spans_page(key),
                BlockKind::Directive(_) if boxes == 0 && columns == 0 => {
                    let strip = chapter.comic(i).and_then(|c| c.strip());
                    wrap = strip.is_some_and(|s| s.page && s.position == crate::comics::StripPosition::Here);
                }
                _ => {}
            }
            // The physical frame has the inserted container's ordinal.
            // Its opening fence still consumes a position before the children.
            order.record(i, cursor - usize::from(outer_group));
            if !outline.notes.is_empty() {
                for span in b.text.spans.iter() {
                    if let Inline::Footnote(key) = &span.role {
                        calls.entry(key).or_insert(cursor);
                    }
                }
            }
            if outline.endnotes {
                let id = BlockId { chapter: chapter.number, index: i };
                for (j, span) in b.text.spans.iter().enumerate() {
                    // Printed addresses call notes after the words of a link.
                    let calls = [outline.note_key(id, j, &span.role), outline.links.call(id, j)];
                    for key in calls.into_iter().flatten() {
                        let set = outline.notes.contains_key(&(chapter.number, key.clone()));
                        if set && !order.ends.contains_key(key) && !due.contains(key) {
                            due.push(key.clone());
                        }
                    }
                }
            }
            if wrap {
                order.inner.push(i);
            }
            cursor += 1 + usize::from(closes) + 2 * usize::from(wrap);
            if matches!(b.kind, BlockKind::Begin(_))
                && let Some((ordinal, _)) = outline.detached_statement(BlockId { chapter: chapter.number, index: i })
            {
                order.lists.insert(ordinal, cursor);
                cursor += 1;
            }
        }
        #[cfg(feature = "csl")]
        if let Some(index) = chapter.len().checked_sub(1) {
            order.list(outline, BlockId { chapter: chapter.number, index }, false, &mut cursor);
        }
        order.endnotes(&mut due, &mut cursor);
        for (block, declared) in outline.cited_declarations.iter().filter(|(b, _)| b.chapter == chapter.number) {
            order.citing.extend(
                declared.iter().filter(|(id, _)| id.chapter == chapter.number).map(|(id, _)| (id.index, block.index)),
            );
        }
        for (index, key) in definitions {
            if let Some(&n) = order.ends.get(key) {
                order.notes.insert(index, n);
                order.gathered.push(index);
            } else if let Some(&n) = calls.get(key) {
                order.notes.insert(index, n);
            }
        }
        if order.bases.is_empty()
            && order.inner.is_empty()
            && order.inserted.is_empty()
            && order.notes.is_empty()
            && order.lists.is_empty()
            && order.ends.is_empty()
            && order.citing.is_empty()
            && order.pages.is_empty()
        {
            return None;
        }
        Some(Arc::new(order))
    }
}
