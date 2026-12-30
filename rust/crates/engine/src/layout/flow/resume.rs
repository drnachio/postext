//! Continue a certified run of ordinary paragraphs to the end of the book.
//! The regular cursor carries spacing and column state between small batches.
//! A published page is final for this attempt. Only the snapshot is provisional.
use super::{
    Content, Flow, Geometry, Item, LineRole, Page, PageBreak, Pages, Pagination, Role, balance, bands::Bands, floats,
    furniture, rejoin, run_config,
};
use crate::{
    BlockId, Document, Error, Fragment, Offset, Result, Snapshot, Stage,
    layout::{
        Measured, Plan, Working,
        edit::{Change, Damage, Recomposition, Reflow, independent},
    },
    quality::{RunningFontIssue, running},
    runtime::Job,
    sequence::Sequence,
    vdt::{Entry, Influence, Location},
};
use std::sync::Arc;

// Keep both cancellation and delivery independent of the total book size.
const BATCH: usize = 64;

/// A stable body boundary and inherited mark, plus the distinct running
/// text problems already reported before this revision.
#[derive(Clone, Debug)]
pub(crate) struct Tail {
    first: BlockId,
    heading: furniture::RunningChapter,
    pub(in crate::layout) running: Vec<RunningFontIssue>,
}

impl Tail {
    pub(super) fn new(first: BlockId, heading: furniture::RunningChapter) -> Self {
        Self { first, heading, running: Vec::new() }
    }
}

/// Establish the suffix once, while both the actual solver input and the
/// retained measurements exist. A gap (including a hidden directive), a
/// substituted paragraph or another content kind terminates the proof.
pub(super) fn eligible(plan: &Plan<'_>, work: &Working<'_>, items: &[Item]) -> Option<BlockId> {
    let styles = plan.styles;
    let page = &styles.page;
    if !work.unreserved
        || !work.sheets.is_empty()
        || !work.influence.is_empty()
        || page.side.is_some()
        || styles.settings["lineNumbers"]["enabled"] == true
        || page.columns > 1 && page.balance
        || plan.outline.dependent
        || super::leaves::waits(plan)
        || !plan.outline.parts.is_empty()
        || !plan.outline.sections.is_empty()
        || furniture::depends_on_total(styles)
        || furniture::marks::used(styles)
        || items.iter().any(super::Item::counts_pages)
    {
        return None;
    }
    let chapter = plan.chapters.len().checked_sub(1)?;
    let parsed = &plan.chapters[chapter];
    let entries = work.measured.get(chapter)?;
    let depth = page.writing.depth(page.content_area(0));
    let mut first = parsed.len();
    for (item, block) in items.iter().rev().zip(parsed.blocks.iter_rev()) {
        let Content::Text { paragraph, kind: LineRole::Body, marker: None, generated: None } = &item.content else {
            break;
        };
        let id = item.id;
        if id.chapter != chapter || id.index + 1 != first || item.role != Role::Paragraph || item.anchor.is_some() {
            break;
        }
        let Some(record) = entries[id.index].as_deref() else { break };
        let style = &item.style;
        if style.text.leading > depth
            || paragraph.opening.is_some()
            || paragraph.lines.is_empty()
            || !Arc::ptr_eq(&record.paragraph.lines, &paragraph.lines)
            || !Arc::ptr_eq(&record.style, style)
            || !ordinary(styles, record, block)
        {
            break;
        }
        first = id.index;
    }
    (first < parsed.len()).then_some(BlockId { chapter, index: first })
}

struct Sheets<'a> {
    old: &'a Snapshot,
    heading: &'a furniture::RunningChapter,
    design: furniture::Design<'a>,
    cache: furniture::Cache,
    composer: &'a mut crate::Composer,
    first: usize,
    pages: Vec<(Arc<Page>, usize)>,
    damage: Vec<Damage>,
    pieces: Vec<Fragment>,
}

impl Sheets<'_> {
    fn index(&self) -> usize {
        self.first + self.pages.len()
    }
    fn finish(&mut self, bands: Bands<'_>, job: &mut Job<'_>) -> Result<()> {
        let index = self.index();
        let columns = bands.finish();
        let pieces = std::mem::take(&mut self.pieces);
        let page = if let Some(previous) = self.old.pages.get(index) {
            if previous.columns == columns && previous.fragments.as_ref() == pieces.as_slice() {
                self.pages.push((previous.clone(), previous.finding_lines().count()));
                return Ok(());
            }
            Page { columns, fragments: pieces.into(), ..previous.as_ref().clone() }
        } else {
            // No restart occurs inside the certified run. Continue the
            // last folio, including any format selected before the run.
            let (last, _) = self.pages.last().ok_or(Error::InvalidPosition)?;
            let format = &last.number_format;
            let mut page = Pages::body(
                &self.old.styles().page,
                index,
                last.number.saturating_add(1),
                format,
                format.as_ref() == "decimal",
                columns,
                pieces.into(),
            );
            // No definition can read the total. The count is still unknown.
            let heading = furniture::Heading { chapter: self.heading, top: self.heading, words: &Default::default() };
            Pages::decorate(&mut self.cache, &self.design, self.composer, &mut page, heading, Default::default())?;
            page
        };
        job.page(&page, None)?;
        self.damage.push(Damage { page: index, bounds: page.bounds, block: None });
        let count = page.finding_lines().count();
        self.pages.push((Arc::new(page), count));
        Ok(())
    }
}

/// Both the short trial and the stored suffix must exclude the same
/// changes to the natural lines, flow dependencies and source mapping.
pub(super) fn ordinary(styles: &crate::Styles, record: &Measured, block: &crate::Block) -> bool {
    let style = &record.style;
    !style.span
        && !style.hidden
        && !style.keep_next
        && style.break_before == PageBreak::Auto
        && !balance::Adjustable::read(styles).takes(style)
        && record.opening.is_none()
        && record.paragraph.opening.is_none()
        && independent(block, style.math.enabled, styles.page.writing.vertical())
        && record.text == block.text
        && record.length == block.length.utf16
}

pub(super) fn item(id: BlockId, record: &Measured) -> Item {
    Item {
        skip: 0.,
        id,
        role: Role::Paragraph,
        anchor: None,
        style: record.style.clone(),
        content: Content::Text {
            paragraph: record.paragraph.clone(),
            kind: LineRole::Body,
            marker: None,
            generated: None,
        },
    }
}

pub(in crate::layout) fn resume(
    old: &Snapshot,
    doc: &Document,
    change: &Change,
    session: &mut crate::Session,
    job: &mut Job<'_>,
) -> Result<Option<Recomposition>> {
    let Some(tail) = old.tail.as_deref() else { return Ok(None) };
    let eligible = tail.first;
    let max_pages = session.options.max_pages;
    let id = change.id;
    if id.chapter != eligible.chapter || id.index < eligible.index || change.measured.paragraph.opening.is_some() {
        return Ok(None);
    }
    let Some((first, start)) = rejoin::boundary(old, id) else { return Ok(None) };
    if start.index < eligible.index
        || old.diagnostics.touches_tail(start, first)
        || old.restarts.last().is_some_and(|&n| n > first)
        || old.page(old.page_count() - 1).is_none_or(|p| p.number < 0)
    {
        return Ok(None);
    }
    let entries = &old.chapters.get(id.chapter).ok_or(Error::InvalidPosition)?.entries;
    let mut source = entries.iter_from(start.index);
    let len = entries.len() - start.index;
    let styles = old.styles();
    let plan = Geometry {
        start: 0,
        chapters: &[],
        exercises: None,
        rows: super::RowOrigin::Paragraph,
        styles,
        max_pages,
        levers: &super::stretch::NONE,
        joint: super::Joint::WHOLE,
        left: None,
    };
    let config = run_config(&plan);
    let seats = floats::Seats::none(&plan);
    let mut flow = Flow::default();
    flow.cursor.page_index = first.try_into().map_err(|_| Error::Limit("pages"))?;
    let mut output = Pagination::default();
    let empty = Pagination::default();
    let style = &styles.page;
    let frames = |n| Bands::new(&empty, n, style.content_area(n), style, style.frames(n, styles.body.rtl));
    let mut bands = frames(first);
    let mut sheets = Sheets {
        old,
        heading: &tail.heading,
        design: furniture::Design::retained(doc, old, session.options.strict_fonts),
        cache: furniture::Cache::default(),
        composer: &mut session.composer,
        first,
        pages: Vec::with_capacity((old.page_count() - first).min(BATCH)),
        damage: Vec::new(),
        pieces: Vec::new(),
    };
    let mut items = Vec::with_capacity(BATCH.min(len));
    let mut previous = Vec::with_capacity(BATCH.min(len));
    let mut places = Vec::new();
    let mut updated = Vec::with_capacity(BATCH.min(len));
    let mut visited = 0;
    let mut end = None;
    'batches: while updated.len() < len {
        job.send(Stage::Paginate, updated.len(), None)?;
        items.clear();
        previous.clear();
        output.slices.clear();
        for entry in source.by_ref().take(BATCH) {
            let at = BlockId { chapter: id.chapter, index: start.index + updated.len() + items.len() };
            let record =
                if at == id { &change.measured } else { entry.measured.as_ref().ok_or(Error::InvalidPosition)? };
            items.push(item(at, record));
            previous.push(entry);
        }
        // A body-only run has no keep-with-next, lookahead or closing
        // rebalance. Splitting the input here never splits an input item.
        let consumed = flow.run(
            &plan,
            super::BodyRun { items: &items, next: None, turns: None },
            (0, 0),
            config,
            &seats,
            &mut output,
        )?;
        if consumed != items.len() || consumed == 0 {
            return Err(Error::Layout("incomplete body run".into()));
        }
        visited += consumed;
        for s in &output.slices {
            if s.page != sheets.index() {
                if sheets.pieces.is_empty() || s.page != sheets.index() + 1 {
                    return Err(Error::Layout("non-contiguous body run".into()));
                }
                sheets.finish(bands, job)?;
                bands = frames(s.page);
            }
            let item = &items[s.item];
            let piece = bands.fragment(&plan, item, s, bands.rect(s, item));
            if updated.is_empty()
                && places.is_empty()
                && item.id != id
                && old.page(first).is_none_or(|p| p.fragments[0] != piece)
            {
                return Ok(None);
            }
            // A whole unchanged paragraph entering an empty first column
            // has no carry, keep, margin or widow state. Only the exact
            // physical match in this slot can release the remaining suffix.
            if item.id.index > id.index
                && s.column == 0
                && s.lines.start == 0
                && sheets.pieces.is_empty()
                && old.page(s.page).is_some_and(|p| p.fragments.first() == Some(&piece))
            {
                end = Some(s.page);
                break 'batches;
            }
            places.push(Location { page: s.page, fragment: sheets.pieces.len() });
            let last = piece.last;
            bands.push(&plan, item, s, piece, &mut sheets.pieces);
            if last {
                let prior = previous[s.item];
                let moved = prior.locations.as_ref() != places;
                let entry = if !moved && item.id != id {
                    prior.clone()
                } else {
                    Arc::new(Entry {
                        locations: if moved { Arc::from(places.as_slice()) } else { prior.locations.clone() },
                        measured: if item.id == id { Some(change.measured.clone()) } else { prior.measured.clone() },
                        influence: Influence::Free,
                    })
                };
                updated.push((entry, Offset::ZERO));
                places.clear();
            }
        }
    }
    let (page_end, reflow) = if let Some(at) = end {
        (at, Reflow::Region)
    } else {
        sheets.finish(bands, job)?;
        (old.page_count(), Reflow::Publication)
    };
    job.send(Stage::Paginate, visited, Some(visited))?;
    let entry_end = start.index + updated.len();
    let entries = entries.splice(start.index..entry_end, Sequence::from_items(updated));
    job.cancel.check()?;
    let pages = old.pages.splice(first..page_end, Sequence::from_items(sheets.pages));
    let (mut snapshot, damage) = change.commit(old, doc, entries, pages, sheets.damage, visited - 1)?;
    if snapshot.page_count() > old.page_count() {
        let added = snapshot.pages.iter_from(old.page_count()).map(AsRef::as_ref);
        let mut findings = Vec::new();
        let coverage = running::findings(added, &tail.running, &mut findings);
        if !coverage.is_empty() {
            let state = snapshot.tail.as_mut().ok_or(Error::InvalidPosition)?;
            Arc::make_mut(state).running.extend(coverage);
            snapshot.diagnostics.append_pages(findings);
        }
    }
    Ok(Some((snapshot, damage, reflow)))
}
