//! Compose one chapter with the ordinary solver and leave the others on
//! their pages. A chapter starts on a fresh page, so nothing before it
//! reaches its text except the numbers and names that the book keeps.
//! The chapter stands when it fills the same sheets as before and nothing
//! that another chapter prints has changed.
use super::{Content, Item, LineRole, Pages, Plan, Role, Settled, furniture};
use crate::{
    BlockId, Composer, Diagnostic, Document, Error, Offset, Page, Result, Snapshot, Statistics,
    layout::{
        Labels, Outline, Working,
        edit::{Change, Damage, Recomposition, Reflow},
        measure, opening, places, scopes,
    },
    runtime::Job,
    sequence::Sequence,
    vdt::{Entry, Location},
};
use std::sync::Arc;
use std::{cell::RefCell, collections::BTreeMap, ops::Range};

/// What a chapter reads from the rest of a composed book.
pub(crate) struct Book {
    pub(in crate::layout) outline: Outline,
    pub(in crate::layout) labels: Labels,
    pub(in crate::layout) places: places::Places,
    /// The chapter that first asks for each resource.
    pub(in crate::layout) seen: BTreeMap<Arc<str>, usize>,
    /// Findings that precede the layout.
    pub(in crate::layout) findings: usize,
    /// The sheets of the composed pages and the places of the titles that
    /// a design reads.
    pub(in crate::layout) positions: BTreeMap<BlockId, usize>,
    pub(in crate::layout) headings: BTreeMap<BlockId, crate::layout::headings::Location>,
    /// Its chapters can be set again one by one.
    pub(in crate::layout) apart: bool,
    /// End of the findings of the flow. Those after it come from the pages.
    pub(in crate::layout) laid: usize,
    /// Ends of the steps of the flow in them.
    pub(in crate::layout) steps: [usize; 3],
    /// Some findings of the flow have a detail that names them by number.
    pub(in crate::layout) detailed: bool,
}

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Book").field("labels", &self.labels.len()).finish_non_exhaustive()
    }
}

impl Book {
    /// Whether the chapters of a composition can be set again one by one.
    pub(in crate::layout) fn holds(
        styles: &crate::Styles,
        outline: &Outline,
        work: &Working<'_>,
        pages: &[Arc<Page>],
    ) -> bool {
        !work.whole
            && outline.parts.is_empty()
            && outline.fences.is_empty()
            // A mark of an index is found by its place in the text.
            && !outline.needs.marks
            && !styles.settings["dieCuts"].is_object()
            && !crate::layout::leaves::templates(styles)
            && styles.settings["footnotes"]["numbering"] != "spread"
            // These count over the pages of the book.
            && styles.settings["lineNumbers"]["enabled"] != true
            && !furniture::marks::used(styles)
            && pages.iter().all(|p| p.composed.is_none() && p.comic().is_none())
    }
}

/// The chapter to compose and the sheets around it.
pub(in crate::layout) struct Only<'a> {
    pub chapter: usize,
    /// The sheet where placement starts: the last of the chapter before.
    pub start: usize,
    /// The sheets to fill, up to the first of the next chapter.
    pub pages: Range<usize>,
    /// The resources that an earlier chapter already placed.
    pub seen: BTreeMap<Arc<str>, usize>,
    pub total: usize,
    /// The section in force before it.
    pub section: Option<Arc<crate::HeadingSection>>,
    /// The steps that balancing takes in the whole book, when it has others.
    pub steps: Option<super::Steps>,
    /// What the chapter before leaves to it.
    pub left: super::Left,
    /// Its sheets in the book, when it has to keep them.
    old: Option<(&'a Snapshot, &'a Book)>,
    /// The sheets before it.
    from: RefCell<Option<Pages>>,
}

impl<'a> Only<'a> {
    fn find(old: &'a Snapshot, book: &'a Book, chapter: usize) -> Option<Self> {
        let entries = &old.chapters.get(chapter)?.entries;
        let places = || entries.iter().flat_map(|e| e.locations.iter());
        let (first, last) = places().fold((usize::MAX, 0), |(a, b), l| (a.min(l.page), b.max(l.page)));
        if first > last {
            return None;
        }
        let of = |page: usize| old.page(page).map(|p| p.fragments.iter().map(|f| f.block.chapter));
        let start = match (0..first).rev().find(|&n| of(n).is_some_and(|mut c| c.next().is_some())) {
            Some(page) => page,
            None if chapter == 0 => 0,
            None => return None,
        };
        let begins = if chapter == 0 { 0 } else { start + 1 };
        let end = (last + 1..old.page_count())
            .find(|&n| of(n).is_some_and(|mut c| c.next().is_some()))
            .unwrap_or(old.page_count());
        let own = (first..=last).all(|n| of(n).is_some_and(|mut c| c.all(|c| c == chapter)));
        let seen = book.seen.iter().filter(|(_, c)| **c < chapter).map(|(k, c)| (k.clone(), *c)).collect();
        let total = old.page_count();
        let from = RefCell::default();
        let section = old.page(start).filter(|_| chapter > 0).and_then(|p| p.section.clone());
        let steps = (old.chapters.len() > 1).then(|| super::Asks::all(&old.asks).steps());
        let left = super::Asks::left(&old.asks[..chapter.min(old.asks.len())])?;
        let old = Some((old, book));
        own.then_some(Self { chapter, start, pages: begins..end, seen, total, section, steps, left, old, from })
    }

    /// A chapter that goes on after `from` and can take any number of
    /// sheets. The last of them has text of the chapter before.
    pub(super) fn after(
        from: Pages,
        chapter: usize,
        seen: BTreeMap<Arc<str>, usize>,
        (total, steps, left): (usize, super::Steps, super::Left),
    ) -> Self {
        let first = from.ready.len();
        Self {
            chapter,
            start: first.saturating_sub(1),
            pages: first..usize::MAX,
            seen,
            total,
            section: from.ready.last().and_then(|p| p.section.clone()),
            steps: Some(steps),
            left,
            old: None,
            from: RefCell::new(Some(from)),
        }
    }

    /// A line for the page of the chapter before, which is not published.
    pub fn lead(&self, plan: &Plan<'_>, worker: &mut Composer, list: &mut Vec<Item>) -> Result<()> {
        if self.chapter == 0 {
            return Ok(());
        }
        let style = &plan.styles.body;
        let width = crate::Measures::uniform(&1e4);
        let paragraph = worker.text(&crate::markup::Text::plain("a", 0), 1, style, &width)?;
        list.push(Item {
            skip: 0.,
            id: BlockId { chapter: self.chapter - 1, index: 0 },
            role: Role::Paragraph,
            anchor: None,
            style: style.clone(),
            content: Content::Text { paragraph, kind: LineRole::Body, marker: None, generated: None },
        });
        Ok(())
    }

    /// Stop at the first line of the chapters after it. They start on a
    /// sheet of their own, and only that sheet matters.
    pub fn ends(&self, chapter: usize, list: &mut Vec<Item>) -> bool {
        let found = list.iter().position(|i| i.id.chapter > self.chapter && i.lines() > 0);
        if let Some(at) = found.filter(|_| chapter > self.chapter) {
            list.truncate(at + 1);
            return true;
        }
        false
    }

    /// The end of its sheets, if the placed chapter has them for itself.
    pub(super) fn stands(&self, run: &Settled, count: usize) -> Option<usize> {
        let mut next = count;
        let mut last = None;
        for s in &run.placed.slices {
            let chapter = run.items[s.item].id.chapter;
            if chapter > self.chapter {
                next = next.min(s.page);
            } else if chapter == self.chapter {
                if !self.pages.contains(&s.page) {
                    return None;
                }
                last = last.max(Some(s.page));
            }
        }
        if self.old.is_some() {
            return (next == self.pages.end).then_some(next);
        }
        // The blank sheets before the next chapter are part of it.
        let end = last? + 1;
        if next < count { (end <= next).then_some(end) } else { Some(count) }
    }

    /// The state in which the chapter before left the pages.
    pub fn resume(&self, plan: &Plan<'_>) -> Pages {
        if let Some(pages) = self.from.take() {
            return pages;
        }
        let mut pages = Pages::new(plan);
        let Some((old, _)) = self.old.filter(|_| self.chapter > 0) else { return pages };
        pages.ready = old.pages.iter().take(self.pages.start).cloned().collect();
        let begins = BlockId { chapter: self.chapter, index: 0 };
        let heading = plan.outline.chapters.range(..begins).next_back().map(|(_, c)| c.clone()).unwrap_or_default();
        if let Some(last) = pages.ready.last().cloned() {
            pages.follow(&last, heading, plan.styles);
        }
        pages
    }

    /// The new sheets, when the folios after them go on as before.
    pub(super) fn finish(&self, mut pages: Pages, run: &Settled, work: &mut Working<'_>) -> Vec<Arc<Page>> {
        let Some((old, _)) = self.old else {
            let own = pages.ready[self.pages.start..].to_vec();
            work.pages = Some(pages);
            return own;
        };
        let next = old.page(self.pages.end);
        let restarts = run.placed.numbers.contains_key(&self.pages.end);
        if next.is_some_and(|p| !restarts && (p.number != pages.number_at || p.number_format != pages.format)) {
            return Vec::new();
        }
        pages.ready.split_off(self.pages.start)
    }

    /// Whether the lists, references and notes of the book say the same.
    fn quiet(&self, new: &[Arc<Page>], styles: &crate::Styles) -> bool {
        let Some((old, book)) = self.old else { return true };
        let outline = &book.outline;
        let before = || old.pages.iter_from(self.pages.start).take(self.pages.len());
        if outline.needs.resources {
            let list = |pages: &mut dyn Iterator<Item = &Arc<Page>>| {
                let mut found = BTreeMap::new();
                for page in pages {
                    for f in page.fragments.iter() {
                        if let Some(key) = f.resource_key() {
                            found.entry(key.clone()).or_insert((
                                f.block,
                                page.index,
                                page.label.clone(),
                                page.number_format.clone(),
                            ));
                        }
                    }
                }
                found
            };
            if list(&mut before()) != list(&mut new.iter()) {
                return false;
            }
        }
        if outline.dependent {
            let list = |pages: &mut dyn Iterator<Item = &Arc<Page>>| {
                let mut found = Labels::new();
                for page in pages {
                    for f in page.fragments.iter() {
                        found.entry(f.block).or_insert_with(|| page.label.clone());
                    }
                }
                found
            };
            let (a, b) = (list(&mut before()), list(&mut new.iter()));
            // A list of contents asks for the first block from its title on.
            let entry = |l: &Labels, id: BlockId| l.range(id..).next().map(|(_, l)| l.clone());
            let listed = outline.contents.iter().map(|t| t.id).filter(|id| id.chapter == self.chapter);
            let named = outline.targets.values().map(|t| t.block).filter(|id| id.chapter == self.chapter);
            if !listed.clone().all(|id| entry(&a, id) == entry(&b, id))
                || !named.clone().all(|id| a.get(&id) == b.get(&id))
            {
                return false;
            }
        }
        outline.keeps_numbers(new, styles)
    }
}

/// Set the chapter of an edited paragraph again.
pub(in crate::layout) fn attempt(
    old: &Snapshot,
    doc: &Document,
    change: &Change,
    session: &mut crate::Session,
    job: &mut Job<'_>,
) -> Result<Option<Recomposition>> {
    let Some(book) = old.book.as_deref().filter(|b| b.apart) else { return Ok(None) };
    // A finding inside the block could have moved with the words.
    if old.diagnostics.covers(change.id) {
        return Ok(None);
    }
    let at = change.id.chapter;
    let Some(only) = Only::find(old, book, at) else { return Ok(None) };
    if only.pages.end > session.options.max_pages {
        return Ok(None);
    }
    let mut chapters: Vec<_> = old.chapters.iter().map(|c| c.parsed.clone()).collect();
    chapters[at] = change.parsed.clone();
    let scopes = scopes::Scopes::new(doc, &chapters, &session.styles, &session.scopes)?;
    let mut work = Working::part(&chapters, old);
    work.enter(at, change.parsed.len());
    work.heading_positions.clone_from(&book.headings);
    work.measured[at][change.id.index] = Some(change.measured.clone());
    let mut stats = Statistics { measured: change.measurements, ..Statistics::default() };
    let positions = BTreeMap::new();
    let mut found: Vec<Diagnostic> = Vec::new();
    let mut settled = None;
    for pass in 1..=session.options.max_passes {
        job.pass = pass;
        stats.passes = pass;
        let plan = Plan {
            doc,
            chapters: &chapters,
            styles: &session.styles,
            main: &session.styles,
            scopes: &scopes,
            outline: &book.outline,
            exercises: &old.exercises,
            labels: &book.labels,
            places: &book.places,
            positions: &positions,
            strict: session.options.strict_fonts,
            max_pages: session.options.max_pages,
            max_continuations: session.continuations.limit(),
            only: Some(&only),
            main_measure: false,
            part_measure: false,
        };
        work.heading_shifted = false;
        found.clear();
        let mut runs = measure::all(&plan, &mut session.composer, &mut found, &mut stats, &mut work, job)?;
        super::others::measure(&plan, &mut session.composer, &mut runs, &work, job)?;
        let pages = super::paginate(&plan, &mut session.composer, runs, &mut found, &mut stats, &mut work, job)?;
        let reported = !work.media.is_empty() || !work.callout_overflows.is_empty();
        if pages.is_empty() || reported || !work.sheets.is_empty() {
            return Ok(None);
        }
        if !work.heading_shifted {
            settled = Some(pages);
            break;
        }
    }
    let Some(mut pages) = settled.filter(|pages| only.quiet(pages, &session.styles)) else { return Ok(None) };
    let mut asks = old.asks.to_vec();
    if let (Some(own), Some(now)) = (asks.get_mut(at), work.asks.get(at)) {
        *own = *now;
    }
    if only.steps.is_some_and(|steps| steps != super::Asks::all(&asks).steps()) {
        return Ok(None);
    }
    if super::Asks::meet(&old.asks, |c| c == at) || super::Asks::meet(&asks, |c| c == at) {
        return Ok(None);
    }
    // The next chapter goes on from the last band and title of this one.
    let left = |asks: &[super::Asks]| super::Asks::left(&asks[..asks.len().min(at + 1)]);
    if !super::Asks::bears(&asks[asks.len().min(at + 1)..], left(&old.asks), left(&asks)) {
        return Ok(None);
    }
    opening::findings(doc, &pages, &chapters, &mut found);

    let mut damage = Vec::new();
    let mut places: Vec<Vec<Location>> = vec![Vec::new(); change.parsed.len()];
    for page in &mut pages {
        for (fragment, f) in page.fragments.iter().enumerate() {
            if f.block.chapter != at {
                return Ok(None);
            }
            places[f.block.index].push(Location { page: page.index, fragment });
        }
        let prior = old.pages.get(page.index);
        // Each of these is reported once, on its first page.
        if prior.is_none_or(|p| p.running_font_issues != page.running_font_issues) {
            return Ok(None);
        }
        match prior {
            Some(same) if same == page => *page = same.clone(),
            _ => damage.push(Damage { page: page.index, bounds: page.bounds, block: None }),
        }
    }
    let entries = &old.chapters.get(at).ok_or(Error::InvalidPosition)?.entries;
    let mut measured = std::mem::take(&mut work.measured[at]);
    let entries = Sequence::from_items(entries.iter().zip(places).enumerate().map(|(index, (prior, places))| {
        let measured = measured[index].take();
        let influence = work.influence.get(&BlockId { chapter: at, index }).copied().unwrap_or_default();
        let same = prior.locations.as_ref() == places
            && prior.influence == influence
            && match (&prior.measured, &measured) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
        let entry =
            if same { prior.clone() } else { Arc::new(Entry { locations: places.into(), measured, influence }) };
        (entry, Offset::ZERO)
    }));
    let restarts: Vec<_> = {
        let (before, after) = (|n: &&usize| **n < only.pages.start, |n: &&usize| **n >= only.pages.end);
        let kept = &old.restarts;
        kept.iter().filter(before).chain(&work.restarts).chain(kept.iter().filter(after)).copied().collect()
    };
    let fresh = pages.into_iter().map(|page| {
        let count = page.finding_lines().count();
        (page, count)
    });
    let sheets = old.pages.splice(only.pages.clone(), Sequence::from_items(fresh));
    let (mut snapshot, damage) = change.commit(old, doc, entries, sheets, damage, stats.reused_paragraphs)?;
    if !snapshot.keeps_findings(at, &only.pages, book.findings, &found) {
        return Ok(None);
    }
    snapshot.statistics.measured = stats.measured;
    snapshot.statistics.passes = stats.passes;
    if *snapshot.restarts != *restarts {
        snapshot.restarts = restarts.into();
    }
    if *snapshot.asks != *asks {
        snapshot.asks = asks.into();
    }
    snapshot.unreserved &= work.unreserved && stats.passes == 1;
    // The certificate of the closing paragraphs names those of the last
    // chapter.
    if !snapshot.unreserved || !work.influence.is_empty() {
        snapshot.tail = None;
    }
    // In a book of one chapter this is the whole publication.
    let part = only.pages.len() < snapshot.page_count();
    Ok(Some((snapshot, damage, if part { Reflow::Region } else { Reflow::Publication })))
}
