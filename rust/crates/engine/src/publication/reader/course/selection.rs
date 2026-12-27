use super::{Book, CourseItem, Unit};
use crate::{CancellationToken, Diagnostic, Error, Inline, Result};
use std::collections::BTreeSet;
use std::ops::Range;

/// The lesson number identifies its independent storage namespace.
pub(super) enum Entry {
    Branch(String, Vec<Self>),
    Lesson(usize),
}
#[derive(Default)]
pub(super) struct Plan {
    pub units: Vec<Unit>,
    pub included: BTreeSet<usize>,
    pub pages: usize,
}
impl Plan {
    pub fn select(
        &mut self,
        book: &Book<'_>,
        items: &[CourseItem],
        cancel: &CancellationToken,
        diagnostics: &mut Vec<Diagnostic>,
        depth: usize,
    ) -> Result<Vec<Entry>> {
        if depth > 64 {
            return Err(Error::Limit("course organization depth"));
        }
        let mut out = vec![];
        for item in items {
            cancel.check()?;
            match item {
                CourseItem::Group { title, children } => {
                    let branch = self.select(book, children, cancel, diagnostics, depth + 1)?;
                    if !branch.is_empty() {
                        out.push(Entry::Branch(title.clone(), branch))
                    }
                }
                CourseItem::Unit { title, chapter, range } => {
                    if self.units.len() >= 32_000 {
                        return Err(Error::Limit("course units"));
                    }
                    let Some(unit) = self.unit(book, *chapter, range.as_ref(), title, cancel)? else {
                        diagnostics.push(Diagnostic::warning("empty-unit", format!("No content in {title}")));
                        continue;
                    };
                    self.included.extend(&unit.included);
                    self.pages = self.pages.checked_add(unit.pages.len()).ok_or(Error::Limit("course pages"))?;
                    out.push(Entry::Lesson(unit.number));
                    self.units.push(unit)
                }
            }
        }
        Ok(out)
    }
    fn unit(
        &self,
        book: &Book<'_>,
        chapter: usize,
        range: Option<&Range<usize>>,
        title: &str,
        cancel: &CancellationToken,
    ) -> Result<Option<Unit>> {
        let view = book.view;
        let src = &view.document().chapter(chapter).ok_or(Error::InvalidPosition)?.source;
        if let Some(r) = range {
            if r.start > r.end {
                return Err(Error::InvalidPosition);
            }
            src.at_utf16(r.start)?;
            src.at_utf16(r.end)?;
        }
        let contains = |id| range.is_none_or(|r| view.source(id).is_some_and(|s| r.contains(&s.start.utf16)));
        let mut included = BTreeSet::new();
        let mut first = usize::MAX;
        let mut end = 0;
        for i in book.chapters[chapter].clone() {
            cancel.check()?;
            let read = book.items[i].read;
            let source = view.exercises().at(read.id).map_or(read.id, |e| e.start);
            if !contains(source) {
                continue;
            }
            included.insert(i);
            if let Some(t) = read.text {
                for span in t.spans.iter() {
                    if let Inline::Footnote(key) = &span.role
                        && let Some(n) = book.note(chapter, key)
                    {
                        included.insert(n);
                    }
                }
            }
            for loc in view.locations(read.id) {
                first = first.min(loc.page);
                end = end.max(loc.page + 1);
            }
        }
        if range.is_none() {
            // A whole chapter has its blank pages and those with no text.
            for (page, _) in book.pages.iter().enumerate().filter(|(_, own)| **own == chapter) {
                first = first.min(page);
                end = end.max(page + 1);
            }
        }
        if first >= end {
            return Ok(None);
        }
        let owned = view.exercises().chapter(chapter).iter().filter(|e| contains(e.start)).map(|e| e.id).collect();
        Ok(Some(Unit {
            title: title.to_owned(),
            chapter,
            included,
            owned,
            pages: first..end,
            offset: self.pages,
            number: self.units.len(),
        }))
    }
}
