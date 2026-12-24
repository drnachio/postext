//! What the generated lists of a book read from its finished pages.
//! The pages of one pass set the lists of the next.
use super::book_index::Mark;
use crate::{
    BlockId, Page, ParsedChapter,
    vdt::{LineRole, PlacedLine, Role},
};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// Printed folio, with the sheet and the numbering it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Folio {
    pub page: usize,
    pub label: Arc<str>,
    pub format: Arc<str>,
}

impl Folio {
    fn of(page: &Page) -> Self {
        Self { page: page.index, label: page.label.clone(), format: page.number_format.clone() }
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Places {
    /// The first page of each resource and the block that placed it there.
    pub resources: BTreeMap<Arc<str>, (BlockId, Folio)>,
    /// The page of each index mark, in the order of the text.
    pub marks: Vec<Option<Folio>>,
}

/// The positions the lists of a document print.
#[derive(Default)]
pub(crate) struct Needs {
    pub resources: bool,
    pub marks: bool,
}

/// A line of a chapter with the page it is set on.
pub(super) struct Row {
    pub source: Range<usize>,
    pub page: usize,
    /// The fragment that holds it and its number there.
    at: (usize, usize),
}

impl Row {
    pub fn line<'a>(&self, page: &'a Page) -> &'a PlacedLine {
        let f = &page.fragments[self.at.0];
        &page.heading_band(self.at.0).map_or(&f.lines, |band| &band.ordinary)[self.at.1]
    }
}

/// The lines of each chapter in the order of their sources.
pub(super) fn rows(chapters: &[Arc<ParsedChapter>], pages: &[Arc<Page>]) -> Vec<Vec<Row>> {
    let mut rows: Vec<_> = chapters.iter().map(|_| Vec::new()).collect();
    for (n, page) in pages.iter().enumerate() {
        for (i, f) in page.fragments.iter().enumerate() {
            if f.hidden || f.object.is_some() || matches!(f.role, Role::Note(_)) {
                continue;
            }
            // A title set by a design keeps the lines it would have had.
            let lines = page.heading_band(i).map_or(&f.lines, |band| &band.ordinary);
            let mut lines =
                lines.iter().enumerate().filter(|(_, l)| l.role.is_text() || l.role == LineRole::Generated).peekable();
            if lines.peek().is_none() {
                continue;
            }
            let Some(start) = chapters[f.block.chapter].range(f.block.index).map(|r| r.start.utf16) else { continue };
            rows[f.block.chapter].extend(lines.map(|(k, l)| Row {
                source: start + l.line.source.start..start + l.line.source.end,
                page: n,
                at: (i, k),
            }));
        }
    }
    for list in &mut rows {
        list.sort_by_key(|r| (r.source.start, r.page));
    }
    rows
}

/// The page of the line that holds a character. Where no line does, as in a
/// title set by a design, the line before a mark or after it counts.
fn page_of(rows: &[Row], mark: &Mark) -> Option<usize> {
    let at = usize::try_from(mark.anchor).ok()?;
    let next = rows.partition_point(|r| r.source.start <= at);
    let held = rows[next.saturating_sub(64)..next].iter().filter(|r| at < r.source.end).map(|r| r.page).min();
    held.or_else(|| {
        let (before, after) = (next.checked_sub(1).and_then(|i| rows.get(i)), rows.get(next));
        let row = if mark.follows { before.or(after) } else { after.or(before) };
        row.map(|r| r.page)
    })
}

impl super::Outline {
    pub(super) fn locate(&self, chapters: &[Arc<ParsedChapter>], pages: &[Arc<Page>]) -> Places {
        let mut places = Places::default();
        if self.needs.marks && !self.marks.is_empty() {
            let rows = rows(chapters, pages);
            let folio = |mark: &Mark| Some(Folio::of(&pages[page_of(&rows[mark.block.chapter], mark)?]));
            places.marks = self.marks.iter().map(folio).collect();
        }
        if self.needs.resources {
            for page in pages {
                for f in page.fragments.iter() {
                    if let Some(key) = f.resource_key() {
                        places.resources.entry(key.clone()).or_insert_with(|| (f.block, Folio::of(page)));
                    }
                }
            }
        }
        places
    }
}
