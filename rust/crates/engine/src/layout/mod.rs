//! Document planning, measurement, flow, and bounded reference feedback.
mod activities;
mod beside;
#[cfg(feature = "csl")]
mod cited;
mod contents;
pub(crate) use contents::groups_of as contents_groups;
mod cuts;
mod design;
pub(crate) use design::art::destination;
pub(crate) mod edit;
mod exchange;
pub(crate) use exchange::Exchange;
mod flow;
mod folios;
#[cfg(feature = "publication")]
pub(crate) use folios::positive as folio_start;
pub(crate) mod furniture;
mod glossary;
pub(crate) mod gutters;
mod headings;
mod leaves;
#[cfg(feature = "publication")]
pub(crate) use headings::story as heading_story;
pub(crate) use leaves::defined as die_defined;
pub(crate) mod book_index;
mod galley;
mod inset;
mod labels;
mod links;
#[cfg(feature = "publication")]
mod logical;
mod looks;
#[cfg(feature = "publication")]
pub(crate) use {
    book_index::{Format as IndexLook, IndexRow},
    cited::{entries as bibliography_look, place_works},
    contents::Listing,
    furniture::around,
    glossary::{entries as glossary_look, margin::face as definition_look},
    inset::icon_present,
    logical::cite_lines,
    looks::{Look, radii},
    outline::ResourceLabel,
    parts::opening_words as part_words,
};
mod measure;
#[cfg(feature = "publication")]
pub(crate) use measure::stands_flush;
mod objects;
pub(crate) use objects::Drawings;
pub(crate) use parts::{hidden as part_hidden, palette as part_palette};
/// Whether the outline of a picture is known: its polygon, or a trace of its
/// file at its threshold.
#[cfg(feature = "raster")]
pub(crate) fn outlined(spec: &serde_json::Value) -> bool {
    flow::contour::rows(spec).is_some()
}
/// The rows where a placed picture is opaque, when its outline is known.
pub(crate) fn picture_rows(spec: &serde_json::Value, image: &crate::vdt::Image) -> Option<Vec<crate::Rect>> {
    let spans = flow::contour::rows(spec)?;
    let mut shape = flow::contour::Shape::default();
    let crop = image.crop.unwrap_or(crate::Rect::new(0., 0., 1., 1.));
    shape.image(&spans, image.bounds, image.bounds, crop, false);
    Some(shape.spans)
}
pub(crate) use beside::Request;
#[cfg(feature = "publication")]
pub(crate) use objects::{TableLook, header_rows};
pub(crate) use objects::{cell_style, note_style, table_settings};
mod opening;
mod outline;
mod parts;
pub(crate) mod passages;
mod places;
mod printed;
mod reuse;
mod scopes;
mod sections;
mod symbols;
mod verse;
use flow::chapter;
pub(crate) use flow::{Asks, Tail, chapter::Book, fixed::SheetPlan, last_line_number};
pub(crate) use reuse::Measured;
use reuse::{Limits, Moved, Trial, Tried, Working};
pub(crate) use scopes::{Cache as ScopeCache, PageStyles, chapter_settings, page_palette};
#[cfg(feature = "publication")]
pub(crate) use scopes::{ChapterStyle, chapter_styles};
pub(crate) use verse::Verse;
#[cfg(feature = "publication")]
pub(crate) use verse::rows as verse_rows;

use crate::{
    BlockId, CancellationToken, Diagnostic, Document, Error, Line, Offset, Page, Paragraph, ParagraphStyle,
    ParsedChapter, Result, Session, Snapshot, Stage, Statistics, Styles, parallel,
    runtime::Job,
    sequence::Sequence,
    style::PageBreak,
    vdt::{ChapterIndex, Entry, LineRole, Location, Object, PlacedLine, Role},
};
use outline::Labels;
pub(crate) use outline::{BodyBlock, Outline, collapsed, number};
use outline::{Changes, lists_book};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum FloatPosition {
    Auto,
    Unrecognised,
    Top,
    Bottom,
}

/// What the place of a figure changed in it.
#[derive(Clone, Default)]
struct Adjust {
    /// It is set at this part of its size to fit the room of its slot.
    scale: Option<f64>,
    /// The part of its height that a crop took or gave, and whether it
    /// stands in a row at the foot.
    crop: Option<(f64, bool)>,
    /// White under it that keeps it level with those beside it.
    below: f64,
    /// The figure as it was. Another placement starts from it.
    whole: Option<Arc<Display>>,
}

#[derive(Clone)]
struct Display {
    // Number of adjacent text columns for a partial-width float.
    // A completely spanning object uses the page's full flow frame.
    columns: usize,
    frame: Option<objects::Frame>,
    caption: Option<Arc<crate::markup::Text>>,
    caption_background: Option<Arc<(crate::Rect, crate::Color)>>,
    resource_note: Option<Arc<crate::markup::Text>>,
    picture_fit: Option<Arc<objects::PictureFit>>,
    adjust: Adjust,
    /// A table that can be cut between its rows.
    divided: Option<Arc<objects::divide::Divided>>,
    /// The words of the figure beside it and under it.
    margin: Option<Arc<objects::margin::Margin>>,
    floating: Option<FloatPosition>,
    /// The lines beside it leave it this room.
    wrap: Option<Arc<beside::Wrap>>,
    /// It asked for lines beside it in vain.
    refused: Option<beside::Refusal>,
    /// Set in the column of floats beside the text.
    aside: bool,
    object: Option<Arc<Object>>,
    lines: Arc<[PlacedLine]>,
    depth: f64,
}

#[derive(Clone)]
struct ListMarker {
    line: Arc<Line>,
    // Number metrics are established for the whole run before splitting.
    column: f64,
    align: f64,
    // Block-axis displacement relative to the item's first line.
    shift: f64,
}

/// The title of a hidden heading. Its lines have no height.
struct Anchor {
    title: Arc<crate::markup::Text>,
    lines: Vec<Arc<Line>>,
    /// The height its lines would have.
    depth: f64,
}

impl Anchor {
    fn new(
        title: crate::markup::Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        worker: &mut crate::Composer,
    ) -> Result<Self> {
        let set = worker.text(&title, length, style, &crate::Measures::uniform(&width))?;
        let mut lines = set.lines.to_vec();
        let depth = lines.iter().map(|l| l.height).sum();
        for line in lines.iter_mut().map(Arc::make_mut) {
            // The axis of a vertical line runs through its middle.
            line.baseline = if line.writing.vertical() { line.height / 2. } else { 0. };
            line.height = 0.;
        }
        Ok(Self { title: Arc::new(title), lines, depth })
    }
}

#[derive(Clone)]
enum Content {
    // One flow reservation with no ink. The source and outline own the title.
    HeadingAnchor(Arc<Anchor>),
    Designed(Arc<headings::Prepared>),
    Text {
        paragraph: Paragraph,
        kind: LineRole,
        marker: Option<Arc<ListMarker>>,
        generated: Option<Arc<crate::vdt::Generated>>,
    },
    Display(Display),
    Inset(Arc<inset::Frame>),
    Control(Control),
}
#[derive(Clone, Copy, Debug)]
struct Numbering {
    start: Option<i64>,
    format: Option<&'static str>,
    /// It waits for the page after one of this chapter.
    after: Option<usize>,
}

#[derive(Clone)]
enum Control {
    Sheets(Arc<flow::fixed::Set>),
    // Close the current run. Unlike an explicit break, a fence never
    // requests a trailing blank page when nothing follows it.
    PageFence,
    /// The page of a chapter that prints nothing.
    Leaf,
    Comic {
        fence: usize,
        spread: bool,
        text: Option<Arc<[Option<Arc<crate::vdt::ComicText>>]>>,
    },
    Break {
        target: PageBreak,
        force: bool,
        manual: bool,
    },
    Part(Arc<crate::PageStyle>),
    EndPart,
    Number(Numbering),
    Skip(f64),
}
/// Consecutive items on sheets of one geometry.
struct Run {
    styles: Arc<Styles>,
    items: Vec<Item>,
    /// The same items at the measure of the wide column, for a page whose
    /// columns differ.
    wide: Vec<Item>,
    /// And at that of a part page, where it is a third one.
    parted: Vec<Item>,
    /// Set when the run starts below the head of a page. Its sheets come
    /// with the next one.
    door: Option<Box<measure::Door>>,
    /// The manuscript as it is there, when the run does open a page.
    left: Option<Box<measure::Door>>,
    /// A manual page break follows, so the last page is not a closing one.
    broken: bool,
}
impl Run {
    /// The same run, without its door.
    fn copy(&self) -> Self {
        let (styles, items) = (self.styles.clone(), self.items.clone());
        let (wide, parted) = (self.wide.clone(), self.parted.clone());
        Self { styles, items, wide, parted, door: None, left: None, broken: self.broken }
    }
}
#[derive(Clone)]
struct Item {
    id: BlockId,
    role: Role,
    anchor: Option<Arc<str>>,
    style: Arc<ParagraphStyle>,
    content: Content,
    /// Space asked for above it by `:::space`. A column head drops it.
    skip: f64,
}
impl Content {
    /// The words of a paragraph or of a heading with a design.
    fn words(&self) -> Option<&Paragraph> {
        match self {
            Content::Text { paragraph, .. } => Some(paragraph),
            Content::Designed(title) => Some(&title.paragraph),
            _ => None,
        }
    }
}
impl Item {
    fn is_strip(&self) -> bool {
        matches!(&self.content, Content::Display(d) if matches!(d.object.as_deref(), Some(crate::vdt::Object::Comic(_))))
    }
    /// Whether it stands in a frame of its own, and not on lines of text.
    fn boxed(&self) -> bool {
        matches!(self.content, Content::Inset(_))
            || matches!(
                (&self.content, &self.role),
                (Content::Display(_), crate::vdt::Role::Figure | crate::vdt::Role::Table)
            )
    }
    /// A drawn part of an exercise, such as the room for an answer.
    fn written(&self) -> bool {
        matches!(&self.content, Content::Display(d)
            if matches!(d.object.as_deref(), Some(crate::vdt::Object::Table(t)) if t.answer.is_some()))
    }
    /// The record of an entry of a bibliography, which has no block of its
    /// own.
    fn citation(&self) -> Option<&crate::vdt::Generated> {
        match &self.content {
            Content::Text { generated: Some(g), .. } => {
                matches!(g.kind, crate::vdt::GeneratedKind::BibliographyEntry(_)).then_some(g)
            }
            _ => None,
        }
    }
    /// An entry of a bibliography or a note after the text, which carry
    /// their own text.
    fn closing_text(&self) -> Option<&crate::vdt::Generated> {
        self.citation().or(match &self.content {
            Content::Text { generated: Some(g), .. } if matches!(self.role, Role::Note(_)) => Some(g),
            _ => None,
        })
    }
    fn lines(&self) -> usize {
        match &self.content {
            Content::Text { paragraph, .. } => paragraph.lines.len(),
            Content::HeadingAnchor(_) | Content::Designed(_) | Content::Display(_) | Content::Inset(_) => 1,
            Content::Control(_) => 0,
        }
    }
    fn height(&self) -> f64 {
        match &self.content {
            Content::HeadingAnchor(_) => 0.,
            Content::Designed(v) => v.depth,
            Content::Display(d) => d.depth,
            Content::Text { paragraph, .. } if matches!(self.role, Role::Formula) && paragraph.lines.len() == 1 => {
                paragraph.depth
            }
            Content::Inset(frame) => frame.depth(0..frame.rows()),
            Content::Text { paragraph, .. } => match self.style.band {
                Some((depth, _)) => depth / paragraph.lines.len().max(1) as f64,
                None => self.style.text.leading,
            },
            _ => self.style.text.leading,
        }
    }
    /// Whether the item leaves the flow for the column of floats.
    fn aside(&self) -> bool {
        match &self.content {
            Content::Display(d) => d.aside,
            Content::Inset(frame) => frame.aside.is_some(),
            _ => false,
        }
    }
    /// The place a floating object asks for and the columns it covers.
    fn floats(&self) -> Option<(FloatPosition, usize)> {
        match &self.content {
            Content::Display(d) => d.floating.map(|p| (p, d.columns)),
            Content::Inset(frame) if frame.pin.is_some() => Some((FloatPosition::Auto, 1)),
            Content::Inset(frame) => frame.floating.map(|p| (p.position, p.columns)),
            _ => None,
        }
    }
    /// What the lines beside the object leave to it.
    fn wrap(&self) -> Option<&Arc<beside::Wrap>> {
        match &self.content {
            Content::Display(d) => d.wrap.as_ref(),
            Content::Inset(frame) => frame.wrap.as_ref(),
            _ => None,
        }
    }
    fn refused(&self) -> Option<beside::Refusal> {
        match &self.content {
            Content::Display(d) => d.refused,
            Content::Inset(frame) => frame.refused,
            _ => None,
        }
    }
    fn initial(&self) -> Option<&crate::Initial> {
        if let Content::Text { paragraph, .. } = &self.content { paragraph.initial() } else { None }
    }
    /// Its titles with a design, with the fragments made from it.
    fn titles<'a>(&'a self, fragments: &[crate::Fragment], first: usize, out: &mut Vec<headings::Entry<'a>>) {
        match &self.content {
            Content::Designed(prepared) => out.push(headings::Entry { index: first, style: &self.style, prepared }),
            Content::Inset(frame) => frame.titles(fragments, first, out),
            _ => (),
        }
    }
    /// Whether one of them prints the number of pages.
    fn counts_pages(&self) -> bool {
        match &self.content {
            Content::Designed(title) => title.depends_on_total,
            Content::Inset(frame) => frame.items().any(Self::counts_pages),
            Content::Control(Control::Sheets(set)) => set.counts_pages(),
            _ => false,
        }
    }
    fn splittable(&self) -> bool {
        matches!(&self.content, Content::Text { .. }) && !matches!(self.role, Role::Heading(_))
    }
    fn control(id: BlockId, control: Control, styles: &Styles) -> Self {
        Self {
            id,
            role: Role::Other("control".into()),
            anchor: None,
            style: styles.body.clone(),
            content: Content::Control(control),
            skip: 0.,
        }
    }
}

struct Plan<'a> {
    doc: &'a Document,
    chapters: &'a [Arc<ParsedChapter>],
    // The styles in effect. A chapter, a section or a part has its own.
    styles: &'a Styles,
    /// The same without the changes of a section to its own text, for what
    /// floats out of it.
    main: &'a Styles,
    scopes: &'a scopes::Scopes,
    outline: &'a Outline,
    exercises: &'a crate::exercises::Exercises,
    labels: &'a Labels,
    places: &'a places::Places,
    positions: &'a BTreeMap<BlockId, usize>,
    strict: bool,
    max_pages: usize,
    max_continuations: usize,
    /// Compose one chapter and leave the others as they were.
    only: Option<&'a chapter::Only<'a>>,
    /// Measure what has no measure of its own for the main column of the
    /// page instead of the narrowest one.
    main_measure: bool,
    /// Then the part page, whatever the columns are.
    part_measure: bool,
}

fn index(
    doc: &Document,
    outline: &Outline,
    flow_columns: bool,
    chapters: Vec<Arc<ParsedChapter>>,
    pages: &[Arc<Page>],
    work: Working<'_>,
    kept: &[Option<Arc<ChapterIndex>>],
) -> Sequence<Arc<ChapterIndex>> {
    let kept = |chapter: usize| kept.get(chapter).and_then(Option::as_ref);
    let mut locations: Vec<Vec<Vec<Location>>> = chapters
        .iter()
        .enumerate()
        .map(|(i, chapter)| if kept(i).is_some() { vec![] } else { vec![vec![]; chapter.len()] })
        .collect();
    let mut links = BTreeMap::<usize, crate::vdt::FrameIndex>::new();
    for page in pages {
        if let Some(sheet) = &page.composed {
            for (i, frame) in sheet.frames.iter().enumerate() {
                if frame.facing.is_none() && (frame.continued_from.is_some() || frame.continues_to.is_some()) {
                    links.entry(sheet.first.chapter).or_default().insert(frame.id.clone(), (page.index, i));
                }
            }
        }
        for (i, f) in page.fragments.iter().enumerate() {
            if kept(f.block.chapter).is_some() {
                // A sheet belongs to one of these chapters.
                break;
            }
            locations[f.block.chapter][f.block.index].push(Location { page: page.index, fragment: i })
        }
    }
    Sequence::from_items(chapters.into_iter().zip(locations).zip(work.measured).enumerate().map(
        |(chapter, ((parsed, places), records))| {
            if let Some(index) = kept(chapter) {
                return (index.clone(), Offset::ZERO);
            }
            let seeds: Vec<_> = parsed
                .comics()
                .filter_map(|(i, _)| {
                    places[i]
                        .iter()
                        .any(|loc| pages[loc.page].fragments[loc.fragment].comic().is_some_and(crate::Comic::seeded))
                        .then_some(i)
                })
                .collect();
            let seeded = (!seeds.is_empty()).then(|| seeds.into());
            let entries =
                Sequence::from_items(places.into_iter().zip(records).enumerate().map(|(index, (loc, measured))| {
                    let influence = work.influence.get(&BlockId { chapter, index }).copied().unwrap_or_default();
                    (Arc::new(Entry { locations: loc.into(), measured, influence }), Offset::ZERO)
                }));
            let exchange = Exchange::build(doc, &parsed, outline, flow_columns);
            let frames = links.remove(&chapter).map(Arc::new);
            (Arc::new(ChapterIndex { parsed, entries, exchange, frames, seeded }), Offset::ZERO)
        },
    ))
}

pub(crate) fn compose(session: &mut Session, doc: &Document, job: &mut Job<'_>) -> Result<Snapshot> {
    compose_reusing(session, doc, None, job)
}

struct Revision<'a> {
    previous: &'a Snapshot,
    changed: usize,
    parsed: Option<Arc<ParsedChapter>>,
    seed: Option<(BlockId, Arc<Measured>, usize)>,
}

fn compose_reusing(
    session: &mut Session,
    doc: &Document,
    revision: Option<Revision<'_>>,
    job: &mut Job<'_>,
) -> Result<Snapshot> {
    if doc.chapter_count() == 0 {
        // Such as a design file, which has only settings.
        return Err(Error::Layout("the book has no chapters".into()));
    }
    let old = revision.as_ref().map(|r| (r.previous, r.changed));
    // What the last composition drew again and did not tell is of its text.
    drop(session.composer.drawings.notices());
    let mut beside = glossary::margin::Fallback::default();
    if let Some(snapshot) = compose_pages(session, doc, revision, &mut beside, job)? {
        return Ok(snapshot);
    }
    // Some definitions go to the foot of the page and move the text.
    session.parser.footnoted.clone_from(&beside.notes);
    let revision = old.map(|(previous, changed)| Revision { previous, changed, parsed: None, seed: None });
    let result = compose_pages(session, doc, revision, &mut beside, job);
    session.parser.footnoted.clear();
    result?.ok_or_else(|| Error::Layout("the notes of a margin are set once".into()))
}

/// The chapters of a book, read by several workers. Empty when one of them
/// takes no longer, and without those that a cancellation left.
fn read_ahead(session: &Session, doc: &Document, cancel: &CancellationToken) -> Vec<Option<Result<ParsedChapter>>> {
    /// Bytes under which threads cost more than they give.
    const ENOUGH: usize = 1 << 16;
    let workers = session.options.workers();
    let chapters: Vec<usize> = (0..doc.chapter_count()).collect();
    let length = |c: &usize| doc.chapter(*c).map_or(0, |c| c.source.len().utf8);
    if workers < 2 || chapters.len() < 2 || chapters.iter().map(length).sum::<usize>() < ENOUGH {
        return vec![];
    }
    let parser = || session.parser.beside();
    parallel::map(&chapters, workers, parser, |parser, &c| (!cancel.is_cancelled()).then(|| parser.chapter(doc, c)))
}

/// Two pages that look the same can still have other remedies to offer for a
/// frame that is too short.
fn same_shortfalls(a: &Page, b: &Page) -> bool {
    match (&a.composed, &b.composed) {
        (Some(a), Some(b)) => a.shortfalls.tells(&b.shortfalls),
        _ => true,
    }
}

/// Nothing when the document must be composed again with the notes of
/// `beside`.
fn compose_pages(
    session: &mut Session,
    doc: &Document,
    revision: Option<Revision<'_>>,
    beside: &mut glossary::margin::Fallback,
    job: &mut Job<'_>,
) -> Result<Option<Snapshot>> {
    let mut stats = Statistics::default();
    let mut chapters = Vec::with_capacity(doc.chapter_count());
    let mut initial = doc.diagnostics().to_vec();
    initial.extend_from_slice(&session.initial);
    initial.extend(session.styles.side_warnings());
    for n in session.styles.section_margin_notices(doc.config()) {
        initial.push(crate::Diagnostic::warning(
            n.kind,
            format!("{} = {} leaves no usable frame. Using {} from the page.", n.path, n.value, n.used),
        ));
    }
    crate::style::PageStyle::column_warnings(doc.config(), &mut initial);
    folios::settings(doc, &session.styles, &mut initial);
    let mut read = if revision.is_none() { read_ahead(session, doc, job.cancel) } else { vec![] }.into_iter();
    for c in 0..doc.chapter_count() {
        job.send(Stage::Parse, c, Some(doc.chapter_count()))?;
        let chapter = if let Some(update) = &revision
            && c != update.changed
            && let Some(previous)=update.previous.chapters.get(c)
            // Structural edits can change definitions or the first use of an
            // acronym in a different chapter. Independent prose cannot.
            && (update.parsed.is_some() || !previous.parsed.glossary_uses)
        {
            previous.parsed.clone()
        } else if let Some(parsed) = revision.as_ref().and_then(|u| u.parsed.clone()) {
            stats.parsed_blocks += 1;
            parsed
        } else {
            let ahead = read.next().flatten();
            let chapter = ahead.unwrap_or_else(|| session.parser.chapter(doc, c))?;
            stats.parsed_blocks += chapter.len();
            stats.parsed_chapters += 1;
            Arc::new(chapter)
        };
        initial.extend_from_slice(&chapter.diagnostics);
        if session.styles.page.writing.vertical() {
            for (index, block) in chapter.blocks().enumerate() {
                if !block.text.value.contains('\t') {
                    continue;
                }
                for span in block.text.spans.iter() {
                    if matches!(&span.role, crate::Inline::Mark(n) if &**n == "tab")
                        && let Some(local) = &span.replacement
                        && let Some(range) = chapter.range(index).and_then(|b| b.units(doc, local.clone()))
                    {
                        initial.push(
                            Diagnostic::warning("tabInVerticalText", "Vertical text sets a tab as a word space.")
                                .at(range),
                        );
                    }
                }
            }
        }
        chapters.push(chapter);
    }
    #[cfg(feature = "csl")]
    {
        let book = doc.context().and_then(|c| c.cited());
        cited::place_works(doc, &mut chapters, &session.styles.settings, book.as_deref());
    }
    job.send(Stage::Parse, chapters.len(), Some(chapters.len()))?;
    let front = chapters.first().map_or(&serde_json::Value::Null, |c| &c.front.metadata);
    let previous = revision.as_ref().map(|r| r.previous);
    let content_review = doc.content_review(front, previous);
    initial
        .extend(content_review.findings.iter().map(|w| crate::Diagnostic::warning("contentInConfig", w.to_string())));
    let mut work = Working::new(&chapters, previous);
    work.workers = session.options.workers();
    let changed = revision.as_ref().map(|r| (r.previous, r.changed));
    let moved = changed.and_then(|(old, at)| Moved::between(at, &old.chapters.get(at)?.parsed, chapters.get(at)?));
    work.moved = moved;
    if let Some((id, paragraph, measurements)) = revision.and_then(|r| r.seed) {
        stats.measured += measurements;
        work.measured[id.chapter][id.index] = Some(paragraph);
    }
    let scopes = scopes::Scopes::new(doc, &chapters, &session.styles, &session.scopes)?;
    let exercises = Arc::new(crate::exercises::resolve(
        &chapters,
        &session.styles,
        |c| scopes.chapter(c),
        doc.locale(),
        job.cancel,
    )?);
    let mut outline = Outline::build_with(doc, &chapters, &session.styles, |c| scopes.chapter(c), true);
    #[cfg(feature = "csl")]
    {
        outline.prepare_citations(doc, &chapters, &session.styles, job.cancel)?;
        let whole = session.styles.settings["citations"]["hyphenateNames"] == false;
        let works = outline.citations.get().filter(|_| whole).map(|edition| edition.context().references());
        // Every word depends on the names, also those measured before.
        if session.composer.keep_names(works.into_iter().flat_map(|works| works.names())) {
            work = Working::new(&chapters, None);
            work.workers = session.options.workers();
        }
    }
    outline.place_exercises(&exercises, &chapters);
    initial.extend_from_slice(&outline.diagnostics);
    // The pages of the last revision are the best guess for this one, and
    // most edits confirm it in a single pass.
    let known = previous.and_then(|p| p.book.as_deref());
    let mut labels = known.map(|b| b.labels.clone()).unwrap_or_default();
    let mut places = known.map(|b| b.places.clone()).unwrap_or_default();
    let mut positions = known.map(|b| b.positions.clone()).unwrap_or_default();
    if let Some(book) = known {
        work.heading_positions.clone_from(&book.headings);
        outline.recall_numbers(&book.outline, &session.styles);
    }
    if let Some(moved) = moved.filter(|_| known.is_some()) {
        moved.rename(&mut labels);
        moved.rename(&mut positions);
        moved.rename(&mut work.heading_positions);
        places.resources.values_mut().for_each(|(id, _)| *id = moved.renamed(*id));
    }
    outline.name_folios(&chapters, |c| scopes.chapter(c), &labels);
    let mut result = Vec::new();
    let mut diagnostics = Vec::new();
    let mut parts = None;
    // In another place of its book, all of its pages can be others.
    let stays = |old: &&Snapshot| {
        let of = |d: &Document| d.context().map(Arc::as_ptr);
        of(old.document()) == of(doc) && old.styles.start == session.styles.start
    };
    if previous.as_ref().is_some_and(stays)
        && scopes.uniform()
        && exercises.all().is_empty()
        && previous.is_some_and(|p| p.exercises.all().is_empty())
    {
        let plan = Plan {
            doc,
            chapters: &chapters,
            styles: &session.styles,
            main: &session.styles,
            scopes: &scopes,
            outline: &outline,
            exercises: &exercises,
            labels: &labels,
            places: &places,
            positions: &positions,
            strict: session.options.strict_fonts,
            max_pages: session.options.max_pages,
            max_continuations: session.continuations.limit(),
            only: None,
            main_measure: false,
            part_measure: false,
        };
        parts = previous.and_then(|old| flow::revision::Revision::new(old, &chapters, &outline, &plan));
    }
    for pass in 1..=session.options.max_passes {
        job.pass = pass;
        stats.passes = pass;
        diagnostics.clone_from(&initial);
        if pass > 1 {
            outline.name_folios(&chapters, |c| scopes.chapter(c), &labels);
        }
        let plan = Plan {
            doc,
            chapters: &chapters,
            styles: &session.styles,
            main: &session.styles,
            scopes: &scopes,
            outline: &outline,
            exercises: &exercises,
            labels: &labels,
            places: &places,
            positions: &positions,
            strict: session.options.strict_fonts,
            max_pages: session.options.max_pages,
            max_continuations: session.continuations.limit(),
            only: None,
            main_measure: false,
            part_measure: false,
        };
        work.heading_shifted = false;
        work.sheets.clear();
        work.media.clear();
        work.callout_overflows.clear();
        let revised = match &mut parts {
            Some(parts) => parts.pass(&plan, &mut session.composer, &mut stats, &mut work, job)?,
            None => None,
        };
        let pages = if let Some(pages) = revised {
            pages
        } else {
            parts = None;
            work.sheets.clear();
            work.media.clear();
            work.callout_overflows.clear();
            let mut runs = measure::all(&plan, &mut session.composer, &mut diagnostics, &mut stats, &mut work, job)?;
            flow::others::measure(&plan, &mut session.composer, &mut runs, &work, job)?;
            job.send(Stage::Paginate, 0, Some(runs.iter().map(|r| r.items.len()).sum()))?;
            flow::paginate(&plan, &mut session.composer, runs, &mut diagnostics, &mut stats, &mut work, job)?
        };
        let next = if outline.dependent { folios::labels(&pages) } else { Default::default() };
        let found = outline.locate(&chapters, &pages);
        let numbers = parts.is_some().then(|| outline.note_numbers.clone());
        let renumbered = outline.renumber(&pages, &session.styles);
        // Recto/verso patches and mirrored margins depend on the
        // physical sheet after preceding text and earlier continuations.
        let mut shifted = false;
        let mut moved = false;
        let mut moved_link = false;
        let mut numbered_marks = false;
        for page in &pages {
            let Some(sheet) = &page.composed else { continue };
            if sheet.continuation == 0 && sheet.half != Some(1) {
                let predicted = positions.insert(sheet.first, page.index).unwrap_or(sheet.index);
                moved = predicted != page.index;
                shifted |= sheet.half.is_none()
                    && predicted % 2 != page.index % 2
                    && (session.styles.page.mirror || session.styles.templates().has_variants(&sheet.template));
            }
            // Either end can print the other end's folio. Its new width
            // can change the number of lines reserved before the cut.
            if moved && !moved_link {
                moved_link = sheet.frames.iter().any(|f| f.continues_to.is_some() || f.continued_from.is_some());
            }
            if !numbered_marks {
                numbered_marks = sheet.reservations.iter().any(|m| m.template.is_some());
            }
        }
        shifted |= moved_link && numbered_marks;
        for page in &pages {
            let Some(f) = page.fragments.first().filter(|f| f.comic().is_some_and(|c| c.strip().is_none())) else {
                continue;
            };
            if f.comic().is_some_and(|c| c.panel_text().is_some() && c.spread().is_none()) {
                let predicted = positions.insert(f.block, page.index).unwrap_or(0);
                shifted |= predicted % 2 != page.index % 2 && session.styles.page.mirror;
            }
        }
        let placed = places == found && (labels == next || outline.same_folios(&labels, &next));
        let done = placed && !renumbered && !shifted && !work.heading_shifted;
        result = pages;
        if done {
            stats.converged = true;
            labels = next;
            break;
        }
        if let Some(parts) = &mut parts {
            if !placed {
                parts.places_moved(&chapters, &outline);
            }
            if let Some(before) = numbers.filter(|_| renumbered) {
                parts.notes_moved(&before, &outline);
            }
        }
        labels = next;
        places = found;
        job.send(Stage::References, pass, Some(session.options.max_passes))?;
    }
    let mut kept = Vec::new();
    if let Some(parts) = parts {
        let drawn = !session.composer.drawings.is_empty();
        match parts.findings(drawn).filter(|_| stats.converged) {
            Some(found) => {
                let ends = |step| initial.len() + found.partition_point(|(s, _)| *s <= step);
                work.steps = [ends(0), ends(1), ends(2)];
                diagnostics.extend(found.into_iter().map(|(_, d)| d));
            }
            // Their order is only known in the whole book.
            None => return compose_pages(session, doc, None, beside, job),
        }
        kept = parts.finish(&mut work);
    }
    let (laid, steps) = (diagnostics.len(), work.steps);
    if !stats.converged {
        diagnostics
            .push(Diagnostic::warning("layout-convergence", "page references did not converge within the pass limit"))
    }
    if glossary::margin::settings(doc).is_some() {
        let worker = &mut session.composer;
        if glossary::margin::place(doc, &session.styles, &chapters, &outline, &mut result, worker, beside)? {
            return Ok(None);
        }
        diagnostics.append(&mut beside.warnings);
    }
    if result.len() > session.options.max_pages {
        return Err(Error::Limit("pages"));
    }
    stats.composed_pages = result.len();
    if let Some(previous) = work.previous {
        for index in 0..result.len() {
            let page = &result[index];
            if let Some(old) = previous.pages.get(index)
                && (Arc::ptr_eq(old, page) || old == page && same_shortfalls(old, page))
                && page.facing_page().is_none_or(|other| {
                    // A facing page stores no second copy of the story.
                    // Treat a change in the borrowed ink as damage even
                    // if the local frame geometry has stayed identical.
                    page.composed.iter().flat_map(|sheet| sheet.frames.iter()).filter(|f| f.facing.is_some()).all(|f| {
                        previous.page(other).and_then(|p| p.repeated_ink(&f.name))
                            == result.get(other).and_then(|p| p.repeated_ink(&f.name))
                    })
                })
            {
                result[index] = old.clone();
                stats.reused_pages += 1;
                stats.composed_pages -= 1;
            }
        }
    }
    let seen = std::mem::take(&mut work.seen);
    let sheets = Arc::new(std::mem::take(&mut work.sheets));
    let asks: Arc<[Asks]> = std::mem::take(&mut work.asks).into();
    let restarts: Arc<[usize]> = std::mem::take(&mut work.restarts).into();
    if result.iter().any(|page| page.composed.is_some()) {
        flow::fixed::check_overflows(
            &result,
            doc,
            &chapters,
            session.continuations.limit(),
            session.styles.page.dpi,
            &mut diagnostics,
        );
        folios::check(&result, &restarts, doc, &chapters, &mut diagnostics);
    }
    opening::findings(doc, &result, &chapters, &mut diagnostics);
    if !session.composer.drawings.is_empty() {
        objects::diagram_findings(&session.styles, &result, &chapters, &mut diagnostics);
    }
    let apart = chapter::Book::holds(&session.styles, &outline, &work, &result);
    let running = crate::quality::running::findings(result.iter().map(AsRef::as_ref), &[], &mut diagnostics);
    let media = std::mem::take(&mut work.media);
    let callout_overflows = std::mem::take(&mut work.callout_overflows);
    let detailed = !media.is_empty() || !callout_overflows.is_empty();
    // Nothing printed depends on a page.
    let unreserved = work.unreserved
        && stats.passes == 1
        && labels.is_empty()
        && places == places::Places::default()
        && work.heading_positions.is_empty()
        && !outline.counts_by_page(&session.styles);
    let headings = std::mem::take(&mut work.heading_positions);
    let tail = work.tail.take().filter(|_| unreserved && stats.converged).map(|mut tail| {
        tail.running = running;
        Arc::new(tail)
    });
    let chapters = index(doc, &outline, session.styles.page.flow, chapters, &result, work, &kept);
    let pages = Sequence::from_items(result.into_iter().map(|page| {
        let at = page.index;
        let known = previous.map(|p| &p.pages).filter(|p| p.get(at).is_some_and(|old| Arc::ptr_eq(old, &page)));
        let count = known.map_or_else(|| page.finding_lines().count(), |p| p.prefix(at + 1) - p.prefix(at));
        (page, count)
    }));
    let mut snapshot = Snapshot {
        document: doc.clone(),
        #[cfg(feature = "publication")]
        versions: crate::runtime::VersionSettings::retain(session, doc),
        exercises,
        styles: session.styles.clone(),
        scopes: session.scopes.clone(),
        fonts: session.composer.fonts().clone(),
        chapters,
        pages,
        restarts,
        asks,
        unreserved,
        tail,
        sheets,
        targets: outline.targets.clone(),
        #[cfg(feature = "csl")]
        citations: outline.citations.get().cloned(),
        #[cfg(feature = "csl")]
        citation_footnotes: match session.styles.settings["footnotes"]["numbering"].as_str() {
            Some("document" | "book") => outline.citation_pages.as_ref().map_or(0, |p| p.calls.len()),
            _ => 0,
        },
        book: stats.converged.then(|| {
            let findings = initial.len();
            Arc::new(Book {
                outline,
                labels,
                places,
                seen,
                findings,
                positions,
                headings,
                apart,
                laid,
                steps,
                detailed,
            })
        }),
        content_review,
        diagnostics: Default::default(),
        statistics: stats,
    };
    if !media.is_empty() {
        snapshot.locate_media_reports(&mut diagnostics, &media, job.cancel)?;
    }
    snapshot.attach_findings(diagnostics, callout_overflows);
    Ok(Some(snapshot))
}
