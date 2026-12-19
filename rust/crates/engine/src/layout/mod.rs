//! Document planning, measurement, flow, and bounded reference feedback.
mod flow;
mod furniture;
mod measure;
mod objects;
mod outline;

use crate::{
    BlockId, Diagnostic, Document, Error, Line, Offset, Page, Paragraph, ParagraphStyle, ParsedChapter, Result,
    Session, Snapshot, Stage, Statistics, Styles,
    runtime::Job,
    sequence::Sequence,
    style::PageBreak,
    vdt::{ChapterIndex, LineRole, Location, Object, PlacedLine, Role},
};
use outline::{Labels, Outline};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
struct Display {
    object: Option<Arc<Object>>,
    lines: Arc<[PlacedLine]>,
    depth: f64,
}

#[derive(Clone)]
enum Content {
    Text { paragraph: Paragraph, kind: LineRole, marker: Option<Arc<Line>> },
    Display(Display),
    Control(Control),
}
#[derive(Clone)]
enum Control {
    Break(PageBreak),
    Number { start: i64, format: String },
    Skip(f64),
}
#[derive(Clone)]
struct Item {
    id: BlockId,
    role: Role,
    anchor: Option<Arc<str>>,
    style: Arc<ParagraphStyle>,
    content: Content,
}
impl Item {
    fn lines(&self) -> usize {
        match &self.content {
            Content::Text { paragraph, .. } => paragraph.lines.len(),
            Content::Display(_) => 1,
            Content::Control(_) => 0,
        }
    }
    fn height(&self) -> f64 {
        match &self.content {
            Content::Display(d) => d.depth,
            _ => self.style.text.leading,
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
        }
    }
}

struct Plan<'a> {
    doc: &'a Document,
    chapters: &'a [Arc<ParsedChapter>],
    styles: &'a Styles,
    outline: &'a Outline,
    labels: &'a Labels,
    strict: bool,
    max_pages: usize,
}

fn index(chapters: Vec<Arc<ParsedChapter>>, pages: &[Arc<Page>]) -> Sequence<Arc<ChapterIndex>> {
    let mut locations: Vec<Vec<Vec<Location>>> = chapters.iter().map(|chapter| vec![vec![]; chapter.len()]).collect();
    for page in pages {
        for (i, f) in page.fragments.iter().enumerate() {
            locations[f.block.chapter][f.block.index].push(Location { page: page.index, fragment: i })
        }
    }
    Sequence::from_items(chapters.into_iter().zip(locations).map(|(parsed, entries)| {
        let locations = Sequence::from_items(entries.into_iter().map(|loc| (Arc::from(loc), Offset::ZERO)));
        (Arc::new(ChapterIndex { parsed, locations }), Offset::ZERO)
    }))
}

pub(crate) fn compose(session: &mut Session, doc: &Document, job: &mut Job<'_>) -> Result<Snapshot> {
    let mut stats = Statistics::default();
    let mut chapters = Vec::with_capacity(doc.chapter_count());
    let mut initial = doc.diagnostics().to_vec();
    initial.extend_from_slice(&session.initial);
    for c in 0..doc.chapter_count() {
        job.send(Stage::Parse, c, Some(doc.chapter_count()))?;
        let chapter = session.parser.chapter(doc, c)?;
        initial.extend_from_slice(&chapter.diagnostics);
        stats.parsed_blocks += chapter.len();
        stats.parsed_chapters += 1;
        chapters.push(Arc::new(chapter));
    }
    job.send(Stage::Parse, chapters.len(), Some(chapters.len()))?;
    let outline = Outline::build(doc, &chapters, &session.styles);
    initial.extend_from_slice(&outline.diagnostics);
    let mut labels = Labels::new();
    let mut result = Vec::new();
    let mut diagnostics = Vec::new();
    for pass in 1..=session.options.max_passes {
        job.pass = pass;
        stats.passes = pass;
        diagnostics.clone_from(&initial);
        let plan = Plan {
            doc,
            chapters: &chapters,
            styles: &session.styles,
            outline: &outline,
            labels: &labels,
            strict: session.options.strict_fonts,
            max_pages: session.options.max_pages,
        };
        let items = measure::all(&plan, &mut session.composer, &mut diagnostics, &mut stats, job)?;
        job.send(Stage::Paginate, 0, Some(items.len()))?;
        let pages = flow::paginate(&plan, &mut session.composer, items, &mut diagnostics, &mut stats, job)?;
        let mut next = BTreeMap::new();
        if outline.dependent {
            for page in &pages {
                for f in page.fragments.iter() {
                    next.entry(f.block).or_insert_with(|| page.label.clone());
                }
            }
        }
        let done = labels == next;
        result = pages;
        if done {
            stats.converged = true;
            break;
        }
        labels = next;
        job.send(Stage::References, pass, Some(session.options.max_passes))?;
    }
    if !stats.converged {
        diagnostics
            .push(Diagnostic::warning("layout-convergence", "page references did not converge within the pass limit"))
    }
    if result.len() > session.options.max_pages {
        return Err(Error::Limit("pages"));
    }
    stats.composed_pages = result.len();
    let chapters = index(chapters, &result);
    let pages = Sequence::from_items(result.into_iter().map(|page| (page, Offset::ZERO)));
    Ok(Snapshot {
        document: doc.clone(),
        styles: session.styles.clone(),
        fonts: session.composer.fonts().clone(),
        chapters,
        pages,
        anchors: Arc::new(outline.anchors),
        diagnostics: diagnostics.into(),
        statistics: stats,
    })
}
