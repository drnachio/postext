//! Compose the chapters that a revision touches and keep the others. A
//! chapter starts on a fresh sheet, so its text stands while nothing that it
//! reads from the book changes. When the chapters before it take more or
//! fewer sheets, its own move, and only what prints a folio is drawn again.
use super::{Asks, Page, Pages, Plan, Result, Role, chapter::Only, coloured};
use crate::{
    BlockId, BlockKind, Composer, Diagnostic, HeadingSection, Offset, ParsedChapter, Snapshot, Statistics,
    layout::{Changes, Outline, Working, furniture::RunningChapter, lists_book, measure},
    runtime::Job,
    sequence::Sequence,
    vdt::{BlankReason, ChapterIndex, Entry, Influence, Location, PageRole},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What the sheets before a chapter leave to it.
#[derive(Clone, PartialEq)]
struct Begin {
    number: i64,
    format: Arc<str>,
    heading: RunningChapter,
    section: Option<Arc<HeadingSection>>,
}

impl Begin {
    fn of(pages: &Pages) -> Self {
        Self {
            number: pages.number_at,
            format: pages.format.clone(),
            heading: pages.heading.clone(),
            section: pages.ready.last().and_then(|p| p.section.clone()),
        }
    }
}

/// A finding and the step of the flow that reports it: the measures, the
/// placement, the sheets or their running matter.
pub(in crate::layout) type Found = (usize, Diagnostic);

/// The step of the flow that ends after the finding `at`.
fn step(steps: &[usize; 3], at: usize) -> usize {
    steps.iter().filter(|&&end| end <= at).count()
}

/// The sheets of a chapter.
struct Unit {
    begin: Begin,
    pages: Vec<Arc<Page>>,
    /// Sheets where the numbering starts again.
    restarts: Vec<usize>,
    /// Resources that no chapter before it asks for.
    seen: BTreeSet<Arc<str>>,
    stale: bool,
    /// What it asked of the balancing of the book.
    asks: Asks,
    /// Its first sheet in the last revision, whose text it still has.
    kept: Option<usize>,
    influence: Vec<(BlockId, Influence)>,
    findings: Vec<Found>,
}

pub(in crate::layout) struct Revision<'a> {
    old: &'a Snapshot,
    units: Vec<Unit>,
    total: usize,
    unreserved: bool,
    /// Findings of the last revision, and the chapter of each.
    before: Vec<(usize, Found)>,
    /// Whether a sheet is the same on both sides of the binding.
    sideless: std::cell::OnceCell<bool>,
}

/// Whether the last thing of a chapter is an instruction for the next page.
fn ends_open(chapter: &ParsedChapter) -> bool {
    let last = (0..chapter.len()).rev().filter_map(|i| chapter.block(i)).find(|b| !matches!(b.kind, BlockKind::End(_)));
    last.is_none_or(|b| matches!(b.kind, BlockKind::Directive(_)) && !lists_book(&b.kind))
}

impl<'a> Revision<'a> {
    /// The chapters of a composed book, if they can be set one by one.
    pub fn new(old: &'a Snapshot, chapters: &[Arc<ParsedChapter>], outline: &Outline, plan: &Plan<'_>) -> Option<Self> {
        let book = old.book.as_deref().filter(|b| b.apart && !b.detailed)?;
        if chapters.len() < 2
            || chapters.len() != old.chapters.len()
            || !book.outline.comparable(outline)
            // Every page can print the title or the author of the book.
            || chapters[0].front.metadata != old.chapters.get(0)?.parsed.front.metadata
            || chapters[..chapters.len() - 1].iter().any(|c| ends_open(c))
            || old.chapters.iter().any(|c| ends_open(&c.parsed))
        {
            return None;
        }
        // A list of the contents stands while the titles do.
        let titles = |c: &ParsedChapter| -> Vec<_> {
            c.blocks().filter(|b| matches!(b.kind, BlockKind::Heading(_))).cloned().collect()
        };
        let contents = outline.same_contents(&book.outline)
            && outline.same_folios(&book.labels, plan.labels)
            && chapters
                .iter()
                .zip(old.chapters.iter())
                .all(|(a, b)| Arc::ptr_eq(a, &b.parsed) || titles(a) == titles(&b.parsed));
        let listed = |b: &crate::Block| {
            let plain =
                matches!(&b.kind, BlockKind::Directive(name) if &**name == "toc") && !b.attrs.contains_key("of");
            lists_book(&b.kind) && !(plain && contents)
        };
        let changes = Changes::between(&book.outline, outline);
        // A caption or a cell can name them as well.
        if !changes.is_empty() && refers(&old.document) {
            return None;
        }
        let mut units: Vec<Unit> = Vec::with_capacity(chapters.len());
        let mut pending = Vec::new();
        let mut begin = Begin::of(&Pages::new(plan));
        for page in old.pages.iter() {
            pending.push(page.clone());
            let mut owners = page.fragments.iter().map(|f| f.block.chapter);
            let Some(chapter) = owners.next() else { continue };
            if owners.any(|c| c != chapter) || chapter > units.len() || chapter + 1 < units.len() {
                return None;
            }
            if chapter == units.len() {
                if let Some(first) = pending.first().filter(|_| chapter > 0) {
                    let last = old.pages.get(first.index - 1)?;
                    let id = BlockId { chapter, index: 0 };
                    let heading = book.outline.chapters.range(..id).next_back().map(|(_, c)| c.clone());
                    begin = Begin {
                        number: last.number.saturating_add(1),
                        format: last.number_format.clone(),
                        heading: heading.unwrap_or_default(),
                        section: last.section.clone(),
                    };
                }
                let parsed = &chapters[chapter];
                let stale = !Arc::ptr_eq(parsed, &old.chapters.get(chapter)?.parsed)
                    || !outline.same_in(&book.outline, chapter)
                    || changes.reach(parsed)
                    || parsed.blocks().any(listed);
                units.push(Unit {
                    begin: begin.clone(),
                    kept: Some(pending[0].index),
                    pages: Vec::new(),
                    restarts: Vec::new(),
                    seen: BTreeSet::new(),
                    stale,
                    asks: old.asks.get(chapter).copied().unwrap_or_default(),
                    influence: Vec::new(),
                    findings: Vec::new(),
                });
            }
            units.last_mut()?.pages.append(&mut pending);
        }
        if units.len() != chapters.len() {
            return None;
        }
        // Blank sheets at the end belong to the last chapter.
        units.last_mut()?.pages.append(&mut pending);
        for &page in old.restarts.iter() {
            let unit =
                units.iter_mut().find(|u| u.pages[0].index <= page && page < u.pages[0].index + u.pages.len())?;
            unit.restarts.push(page);
        }
        for (key, &chapter) in &book.seen {
            units.get_mut(chapter)?.seen.insert(key.clone());
        }
        let mut before = Vec::new();
        for (at, d) in (book.findings..).zip(old.findings_in(book.findings..book.laid)) {
            before.push((owner(&d, &units)?, (step(&book.steps, at), d)));
        }
        Some(Self {
            old,
            units,
            total: old.page_count(),
            unreserved: old.unreserved,
            before,
            sideless: Default::default(),
        })
    }

    /// Lay the book out. `None` when it has to be composed as a whole.
    pub fn pass(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        stats: &mut Statistics,
        work: &mut Working<'_>,
        job: &mut Job<'_>,
    ) -> Result<Option<Vec<Arc<Page>>>> {
        let mut pages = Pages::new(plan);
        let mut seen = BTreeMap::<Arc<str>, usize>::new();
        let mut lost = false;
        let mut shifted = false;
        let steps = Asks::all(&self.old.asks).steps();
        let mut asks: Vec<Asks> = Vec::with_capacity(self.units.len());
        for chapter in 0..self.units.len() {
            job.cancel.check()?;
            asks.extend(chapter.checked_sub(1).map(|before| self.units[before].asks));
            let left = Asks::left(&asks);
            let same = self
                .old
                .asks
                .get(..chapter)
                .is_some_and(|before| Asks::bears(&[self.units[chapter].asks], Asks::left(before), left));
            let begin = Begin::of(&pages);
            let first = pages.ready.len();
            let unit = &mut self.units[chapter];
            let fits = !unit.stale && !lost && same && !unit.seen.iter().any(|key| seen.contains_key(key));
            if fits && begin == unit.begin && unit.pages[0].index == first {
                let end = BlockId { chapter: chapter + 1, index: 0 };
                let heading = plan.outline.chapters.range(..end).next_back().map(|(_, c)| c.clone());
                pages.ready.extend(unit.pages.iter().cloned());
                pages.follow(unit.pages.last().unwrap(), heading.unwrap_or_default(), plan.styles);
                seen.extend(unit.seen.iter().map(|key| (key.clone(), chapter)));
                continue;
            }
            let turned = unit.pages[0].index % 2 != first % 2;
            let sides = !turned || unit.plain() && *self.sideless.get_or_init(|| sideless(plan));
            if fits && sides && unit.moves(plan, work, chapter, &begin) {
                unit.shift(plan, worker, &mut pages, self.total, job)?;
                unit.begin = begin;
                seen.extend(unit.seen.iter().map(|key| (key.clone(), chapter)));
                continue;
            }
            let Some(left) = left else { return Ok(None) };
            let only = Only::after(pages, chapter, seen.clone(), (self.total, steps, left));
            let plan = Plan { only: Some(&only), ..*plan };
            let mut found = Vec::new();
            work.heading_shifted = false;
            work.media.clear();
            work.callout_overflows.clear();
            let mut runs = measure::all(&plan, worker, &mut found, stats, work, job)?;
            super::others::measure(&plan, worker, &mut runs, work, job)?;
            if runs.len() != 1 {
                return Ok(None);
            }
            unit.pages = super::paginate(&plan, worker, runs, &mut found, stats, work, job)?;
            let detailed = !work.media.is_empty() || !work.callout_overflows.is_empty() || !work.sheets.is_empty();
            let Some(after) = work.pages.take().filter(|_| !unit.pages.is_empty() && !detailed) else {
                return Ok(None);
            };
            pages = after;
            let own = unit.pages[0].index..pages.ready.len();
            let mut found: Vec<Found> =
                found.into_iter().enumerate().map(|(at, d)| (step(&work.steps, at), d)).collect();
            found.retain(|(_, d)| match (d.source, d.page) {
                (Some(s), _) => s.chapter == chapter,
                (None, Some(page)) => own.contains(&page),
                (None, None) => true,
            });
            if found.iter().any(|(_, d)| d.source.is_none() && d.page.is_none()) {
                return Ok(None);
            }
            unit.findings = found;
            unit.asks = work.asks.get(chapter).copied().unwrap_or_default();
            unit.begin = begin;
            unit.kept = None;
            unit.stale = work.heading_shifted;
            shifted |= work.heading_shifted;
            unit.restarts = work.restarts.iter().copied().filter(|n| own.contains(n)).collect();
            unit.influence =
                std::mem::take(&mut work.influence).into_iter().filter(|(id, _)| id.chapter == chapter).collect();
            let fresh: BTreeSet<_> = work.seen.iter().filter(|(_, c)| **c == chapter).map(|(k, _)| k.clone()).collect();
            lost |= unit.seen.difference(&fresh).next().is_some();
            seen.extend(fresh.iter().map(|key| (key.clone(), chapter)));
            unit.seen = fresh;
            self.unreserved &= work.unreserved;
        }
        work.heading_shifted = shifted;
        // A step that the whole book takes or leaves reaches every chapter.
        asks.extend(self.units.last().map(|unit| unit.asks));
        let own = |c: usize| self.units[c].kept.is_none();
        if Asks::all(&asks).steps() != steps || Asks::meet(&self.old.asks, own) || Asks::meet(&asks, own) {
            return Ok(None);
        }
        let total = pages.ready.len();
        if total != std::mem::replace(&mut self.total, total) && prints_total(plan) {
            return Ok(None);
        }
        Ok(Some(pages.ready))
    }

    /// The chapters that print a place of the book are set again.
    pub fn places_moved(&mut self, chapters: &[Arc<ParsedChapter>], outline: &Outline) {
        let refers = refers(&self.old.document);
        for (unit, chapter) in self.units.iter_mut().zip(chapters) {
            unit.stale |= refers || outline.prints_folios(chapter);
        }
    }

    /// The chapters whose notes have another number are set again.
    pub fn notes_moved(&mut self, before: &BTreeMap<(usize, Arc<str>), String>, outline: &Outline) {
        for ((chapter, key), number) in &outline.note_numbers {
            if before.get(&(*chapter, key.clone())) != Some(number) {
                self.units[*chapter].stale = true;
            }
        }
    }

    /// The findings of the flow, in the order of a whole composition. `drawn`
    /// when the book has diagrams, which tell each thing once.
    pub fn findings(&self, drawn: bool) -> Option<Vec<Found>> {
        let own = |c: usize| self.units[c].kept.is_none();
        if drawn {
            let texts = |all: &mut dyn Iterator<Item = &Found>| {
                let mut all: Vec<_> = all.map(|(_, d)| d.message.clone()).collect();
                all.sort_unstable();
                all
            };
            let mut before = self.before.iter().filter(|(c, _)| own(*c)).map(|(_, d)| d);
            let mut after = self.units.iter().filter(|u| u.kept.is_none()).flat_map(|u| &u.findings);
            if texts(&mut before) != texts(&mut after) {
                return None;
            }
        }
        let mut all: Vec<(usize, Found)> = Vec::new();
        for (c, (step, d)) in &self.before {
            let Some(first) = self.units[*c].kept else { continue };
            let mut d = d.clone();
            if let Some(page) = &mut d.page {
                *page = *page - first + self.units[*c].pages[0].index;
            }
            all.push((*c, (*step, d)));
        }
        for (c, unit) in self.units.iter().enumerate().filter(|(c, _)| own(*c)) {
            all.extend(unit.findings.iter().map(|d| (c, d.clone())));
        }
        // Each step goes through the book in order, except the placement,
        // which can return to a chapter.
        all.sort_by_key(|(c, (step, _))| (*step, *c));
        let mut placed = all.iter().filter(|(_, (step, _))| *step == 1).map(|(c, _)| *c);
        let first = placed.next();
        placed.all(|c| Some(c) == first).then(|| all.into_iter().map(|(_, d)| d).collect())
    }

    /// Hand over what the chapters set again leave to the index.
    pub fn finish(self, work: &mut Working<'_>) -> Vec<Option<Arc<ChapterIndex>>> {
        work.unreserved = self.unreserved;
        work.whole = false;
        work.tail = None;
        work.seen = BTreeMap::new();
        work.influence.clear();
        work.restarts.clear();
        work.asks = self.units.iter().map(|u| u.asks).collect();
        let mut kept = Vec::with_capacity(self.units.len());
        for (chapter, unit) in self.units.into_iter().enumerate() {
            work.seen.extend(unit.seen.into_iter().map(|key| (key, chapter)));
            work.influence.extend(unit.influence);
            work.restarts.extend(unit.restarts);
            let prior = unit.kept.and_then(|from| Some((from, self.old.chapters.get(chapter)?)));
            kept.push(prior.map(|(from, prior)| moved(prior, from, unit.pages[0].index)));
        }
        kept
    }
}

/// The index of a chapter whose sheets start somewhere else.
fn moved(chapter: &Arc<ChapterIndex>, from: usize, to: usize) -> Arc<ChapterIndex> {
    if from == to {
        return chapter.clone();
    }
    let entries = chapter.entries.iter().map(|entry| {
        let locations = entry.locations.iter().map(|l| Location { page: l.page - from + to, ..*l }).collect();
        (Arc::new(Entry { locations, measured: entry.measured.clone(), influence: entry.influence }), Offset::ZERO)
    });
    Arc::new(ChapterIndex {
        parsed: chapter.parsed.clone(),
        entries: Sequence::from_items(entries),
        exchange: chapter.exchange.clone(),
        frames: chapter.frames.clone(),
        seeded: chapter.seeded.clone(),
    })
}

fn owner(d: &Diagnostic, units: &[Unit]) -> Option<usize> {
    match (d.source, d.page) {
        (Some(s), _) => Some(s.chapter),
        (None, Some(page)) => units.partition_point(|u| u.pages[0].index <= page).checked_sub(1),
        (None, None) => None,
    }
}

/// Whether a design of the book prints one of these fields.
fn prints(settings: &serde_json::Value, names: &[&str]) -> bool {
    match settings {
        serde_json::Value::String(s) => names.iter().any(|name| s.contains(name)),
        serde_json::Value::Array(all) => all.iter().any(|v| prints(v, names)),
        serde_json::Value::Object(all) => all.values().any(|v| prints(v, names)),
        _ => false,
    }
}

/// Whether the words of a resource have a reference.
fn refers(doc: &crate::Document) -> bool {
    doc.resources().iter().any(|r| prints(r.metadata(), &[":ref"]))
}

fn prints_total(plan: &Plan<'_>) -> bool {
    prints(&plan.styles.settings, &["{pageCount", "{totalPages", "{bookTotalPages"])
}

/// Whether nothing in the flow of the book depends on the side of the
/// sheet. The running heads do, and they are drawn again.
fn sideless(plan: &Plan<'_>) -> bool {
    const SIDES: &[&str] = &["odd", "even", "recto", "verso", "inner", "outer", "inside", "outside", "spread"];
    let page = &plan.styles.page;
    let settings = plan.styles.settings.as_object();
    let flows = |key: &str| !matches!(key, "header" | "footer" | "parts" | "pageTemplates");
    !page.mirror
        && !page.writing.vertical()
        && page.side.is_none()
        // A title can go on to a page that faces its text.
        && plan.styles.settings["headings"]["keepWithNextSpread"] != true
        && settings.is_some_and(|s| s.iter().all(|(key, v)| !flows(key) || !prints(v, SIDES)))
        && plan.doc.resources().iter().all(|r| !prints(r.metadata(), SIDES))
        && plan
            .chapters
            .iter()
            .all(|c| c.blocks().all(|b| !b.attrs.values().any(|v| SIDES.iter().any(|side| v.contains(side)))))
}

impl Unit {
    /// Whether no title of it has a design.
    fn plain(&self) -> bool {
        self.pages.iter().all(|page| page.heading_bands.is_empty())
    }

    /// Whether its sheets can stand at `first` as they are, except for what
    /// prints the folio or the running title.
    fn moves(&self, plan: &Plan<'_>, work: &Working<'_>, chapter: usize, begin: &Begin) -> bool {
        let own = BlockId { chapter, index: 0 }..BlockId { chapter: chapter + 1, index: 0 };
        begin.section == self.begin.section
            && self.restarts.is_empty()
            && self.pages.iter().zip(self.begin.number..).all(|(page, number)| {
                page.number == number && page.number_format == self.begin.format && page.part.is_none()
            })
            && work.heading_positions.range(own).next().is_none()
            && (self.plain()
                || ["headings", "headingStyles"].iter().all(|k| !prints(&plan.styles.settings[k], &["{page"])))
    }

    fn shift(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        pages: &mut Pages,
        total: usize,
        job: &mut Job<'_>,
    ) -> Result<()> {
        let title = |page: &Page| {
            let titles = page.fragments.iter().filter(|f| matches!(f.role, Role::Heading(1)));
            titles.filter_map(|f| plan.outline.chapters.get(&f.block)).next_back().cloned()
        };
        for at in 0..self.pages.len() {
            job.cancel.check()?;
            let old = &self.pages[at];
            // A blank sheet before an opener announces it.
            let named = if old.role == PageRole::Blank && old.blank_reason == Some(BlankReason::Parity) {
                self.pages[at..].iter().find(|p| !p.fragments.is_empty()).and_then(|p| title(p))
            } else {
                title(old)
            };
            if let Some(chapter) = named {
                pages.heading = chapter;
            }
            let mut page = pages.renumber(Page::clone(old));
            let paint = coloured(plan, &mut page)?;
            let plan = Plan { styles: paint.as_deref().unwrap_or(plan.styles), ..*plan };
            pages.deliver(&plan, worker, page, Some(total), job)?;
        }
        self.pages = pages.ready[pages.ready.len() - self.pages.len()..].to_vec();
        Ok(())
    }
}
