//! The printed form of the exercises joins the measured flow here. The
//! blocks of an exercise give way to its boxes, paragraphs and drawn parts,
//! and its solution waits for the place the publication gives it.
use super::{BodyBlock, Plan};
use crate::{
    Block, BlockId, BlockKind, Composer, Diagnostic, ParagraphStyle, ParsedChapter, Result, Styles,
    exercises::{
        Exercise, Looks,
        print::{Part, Printed, Questions, Setter},
    },
    markup::Text,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    iter::Peekable,
    sync::Arc,
};

/// Generated paragraphs of exercises count from here, clear of the ones a
/// statement or a bibliography attaches to the same block.
const FIRST: usize = 1 << 31;

pub(super) enum Step<'a> {
    Body(usize, BodyBlock<'a>),
    Part(Part),
}

struct Press<'a, 'b> {
    plan: &'b Plan<'a>,
    worker: &'b mut Composer,
    diagnostics: &'b mut Vec<Diagnostic>,
    seen: &'b mut BTreeSet<BlockId>,
}
impl Setter for Press<'_, '_> {
    fn resolve(&mut self, id: BlockId, b: &Block) -> Text {
        // A block printed twice, as in a key, reports its findings once.
        let mut spare = vec![];
        let out = if self.seen.insert(id) { &mut *self.diagnostics } else { &mut spare };
        self.plan.outline.printed(id, b, self.plan.labels, out)
    }
    fn width(&mut self, label: &str, chip: &str, style: &ParagraphStyle) -> Result<f64> {
        self.worker.label_width(label, chip, style)
    }
}

pub(super) fn cell(
    questions: &mut Questions<'_>,
    plan: &Plan<'_>,
    worker: &mut Composer,
    style: &mut ParagraphStyle,
    raw: &str,
) -> Result<Text> {
    style.chip_styles = questions.looks().chips.clone();
    let text = crate::Parser::cell_contents(raw, plan.doc.config(), true);
    let mut press = Press { plan, worker, diagnostics: &mut vec![], seen: &mut BTreeSet::new() };
    questions.cell(&mut press, text, style)
}

pub(super) struct Source<'a, I: Iterator> {
    steps: Peekable<I>,
    chapter: &'a ParsedChapter,
    queue: VecDeque<Step<'a>>,
    /// Exercises whose solutions wait for the end of the chapter or for a
    /// line that prints them.
    pending: Vec<&'a Exercise>,
    looks: BTreeMap<(usize, String), Arc<Looks>>,
    seen: BTreeSet<BlockId>,
    ordinals: usize,
    ended: bool,
    /// The style last set in a box.
    last: Option<(Arc<Looks>, &'static str, Value, Arc<ParagraphStyle>)>,
}

impl<'a, I: Iterator<Item = (usize, BodyBlock<'a>)>> Source<'a, I> {
    /// The number of the next line that an exercise makes.
    pub fn ordinal(&self) -> usize {
        self.ordinals
    }
    /// Go on from the middle of a chapter.
    pub fn resume(chapter: &'a ParsedChapter, steps: I, ordinal: Option<usize>) -> Self {
        Self { ordinals: ordinal.unwrap_or(FIRST), ..Self::new(chapter, steps) }
    }
    pub fn new(chapter: &'a ParsedChapter, steps: I) -> Self {
        Self {
            steps: steps.peekable(),
            chapter,
            queue: VecDeque::new(),
            pending: vec![],
            looks: BTreeMap::new(),
            seen: BTreeSet::new(),
            ordinals: FIRST,
            ended: false,
            last: None,
        }
    }
    fn looks(&mut self, plan: &Plan<'_>, style: &str) -> Result<Arc<Looks>> {
        // A part sheet sets its text in styles of its own.
        let key = (std::ptr::from_ref(plan.main).addr(), style.to_owned());
        if let Some(looks) = self.looks.get(&key) {
            return Ok(looks.clone());
        }
        let looks = Arc::new(plan.exercises.looks(style, plan.main, &plan.main.locale)?);
        self.looks.insert(key, looks.clone());
        Ok(looks)
    }

    pub fn next(
        &mut self,
        plan: &Plan<'a>,
        story: &Plan<'_>,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<Step<'a>>> {
        loop {
            if let Some(step) = self.queue.pop_front() {
                return Ok(Some(step));
            }
            let Some((index, step)) = self.steps.next() else {
                if self.ended {
                    return Ok(None);
                }
                self.ended = true;
                if let Some(last) = self.chapter.len().checked_sub(1)
                    && self.at_chapter_end(plan)
                {
                    self.list(plan, story, last, None, worker, diagnostics)?;
                }
                continue;
            };
            let id = BlockId { chapter: self.chapter.number, index };
            let BodyBlock::Authored(b) = step else { return Ok(Some(Step::Body(index, step))) };
            match &b.kind {
                BlockKind::Begin(name) if name.as_ref() == "exercise" => {
                    if let Some(ex) = plan.exercises.at(id).filter(|ex| ex.start == id) {
                        self.exercise(ex, plan, story, worker, diagnostics)?;
                        continue;
                    }
                }
                BlockKind::Begin(name) if matches!(name.as_ref(), "solution" | "hint") => {
                    self.skip(index);
                    continue;
                }
                BlockKind::Heading(1) if self.at_chapter_end(plan) => {
                    self.list(plan, story, index, None, worker, diagnostics)?;
                    self.queue.push_back(Step::Body(index, step));
                    continue;
                }
                BlockKind::Directive(name) if name.as_ref() == "solutions" => {
                    self.list(plan, story, index, Some(b), worker, diagnostics)?;
                    continue;
                }
                _ => (),
            }
            return Ok(Some(Step::Body(index, step)));
        }
    }

    /// Whether the part to come ends a list. The options of a question are
    /// written as items, but their exercise prints them as paragraphs.
    pub fn ends_list(&self) -> bool {
        matches!(self.queue.front(), Some(Step::Part(Part::Area(..) | Part::Grid(_) | Part::Text(_) | Part::Open(..))))
    }

    /// Pass a solution or a hint that belongs to no exercise.
    fn skip(&mut self, start: usize) {
        let mut depth = 0usize;
        let mut end = start;
        for i in start..self.chapter.len() {
            match self.chapter.block(i).map(|b| &b.kind) {
                Some(BlockKind::Begin(_)) => depth += 1,
                Some(BlockKind::End(_)) => depth -= 1,
                _ => (),
            }
            if depth == 0 {
                end = i;
                break;
            }
        }
        while self.steps.next_if(|(i, _)| *i <= end).is_some() {}
    }

    fn at_chapter_end(&self, plan: &Plan<'_>) -> bool {
        self.pending.iter().any(|ex| plan.exercises.placement(ex, plan.styles) == "chapterEnd")
    }

    fn exercise(
        &mut self,
        ex: &'a Exercise,
        plan: &Plan<'a>,
        story: &Plan<'_>,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        // Pictures cited inside keep their place after the citing text.
        let mut pictures = vec![];
        while let Some((i, step)) = self.steps.next_if(|(i, _)| *i < ex.end) {
            if matches!(step, BodyBlock::Picture(_)) {
                pictures.push((i, step));
            }
        }
        // The page template already draws an overlay exercise.
        if ex.overlay.is_some() {
            return Ok(());
        }
        let looks = self.looks(story, &ex.style)?;
        let locale = &story.main.locale;
        let sheet = plan.exercises.sheet(ex, &ex.style, self.chapter, story.main, locale, looks);
        let mut press = Press { plan: story, worker, diagnostics, seen: &mut self.seen };
        let mut parts = sheet.print(&mut press, &mut self.ordinals)?;
        match sheet.placement() {
            "after" | "inverted" => sheet.enclosed(&mut press, &mut self.ordinals, &mut parts)?,
            "chapterEnd" | "directive" => self.pending.push(ex),
            _ => (),
        }
        let from = self.queue.len();
        self.queue.extend(parts.into_iter().map(Step::Part));
        for (i, step) in pictures.into_iter().rev() {
            let cites = |s: &Step<'_>| match s {
                Step::Part(Part::Authored(n)) => *n == i,
                Step::Part(Part::Text(p)) => p.id.index == i && p.generated.is_none(),
                _ => false,
            };
            let at =
                (from..self.queue.len()).rev().find(|&n| cites(&self.queue[n])).map_or(self.queue.len(), |n| n + 1);
            self.queue.insert(at, Step::Body(i, step));
        }
        Ok(())
    }

    /// Print the waiting solutions in a box, or those of the whole book.
    fn list(
        &mut self,
        plan: &Plan<'a>,
        story: &Plan<'_>,
        index: usize,
        line: Option<&Block>,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let attr = |name: &str| line.and_then(|b| b.attrs.get(name)).map(String::as_str);
        let at = BlockId { chapter: self.chapter.number, index };
        let book = plan.outline.given.as_deref();
        let whole = attr("scope") == Some("book") && book.is_none_or(|b| !b.solved.is_empty());
        let waiting = std::mem::take(&mut self.pending);
        let first = waiting.first().map(|ex| &ex.style);
        let all: Vec<&'a Exercise> = if whole { plan.exercises.all().iter().collect() } else { waiting };
        let book = book.filter(|_| whole);
        if all.is_empty() && book.is_none() {
            return Ok(());
        }
        let general = plan.exercises.digital.style(None)["id"].as_str().unwrap_or("exercise");
        let locale = &story.main.locale;
        let mut parts = vec![];
        let mut lines = vec![];
        let mut close = None;
        if let Some(book) = book {
            let looks = self.looks(story, general)?;
            let blank = Exercise::blank(at);
            let sheet = plan.exercises.unread(&blank, general, self.chapter, story.main, locale, looks);
            let own = plan.exercises.heading(first, &story.main.settings, locale);
            close = Some(sheet.list(&mut parts, at, attr("title").unwrap_or(&own)));
            let mut chapter = None;
            for ex in &book.solved {
                let title = ex.chapter.as_deref().filter(|_| ex.chapter != chapter);
                chapter.clone_from(&ex.chapter);
                sheet.summary(at, title, (&ex.number, &ex.key, &ex.solution), &mut self.ordinals, &mut lines);
            }
        }
        let mut chapter = None;
        for ex in all.iter().filter(|_| book.is_none()) {
            let source = &plan.chapters[ex.start.chapter];
            let style = if whole { general } else { &ex.style };
            let looks = self.looks(story, style)?;
            let sheet = plan.exercises.sheet(ex, style, source, story.main, locale, looks);
            if close.is_none() {
                let own = sheet.heading();
                close = Some(sheet.list(&mut parts, at, attr("title").unwrap_or(&own)));
            }
            if whole {
                let title = (chapter != Some(ex.start.chapter)).then(|| title(source, ex.start.index));
                chapter = Some(ex.start.chapter);
                sheet.summary(at, title.flatten(), (&ex.number, &ex.key, &ex.solution), &mut self.ordinals, &mut lines);
            } else {
                let mut press = Press { plan: story, worker, diagnostics, seen: &mut self.seen };
                sheet.solution(&mut press, &mut self.ordinals, Some(at), &mut parts)?;
            }
        }
        if let Some(last) = lines.last_mut() {
            last.last = true;
        }
        parts.extend(lines.into_iter().map(|p| Part::Text(Box::new(p))));
        parts.extend(close);
        self.queue.extend(parts.into_iter().map(Step::Part));
        Ok(())
    }

    /// The style of a printed paragraph in the box it stands in.
    pub fn styled(&mut self, p: &Printed, frame: Option<&Value>, styles: &Styles) -> Result<Arc<ParagraphStyle>> {
        let Some(frame) = frame.filter(|v| v.is_object()) else { return Ok(p.looks.base(p.name).clone()) };
        if let Some((looks, name, text, style)) = &self.last
            && Arc::ptr_eq(looks, &p.looks)
            && *name == p.name
            && text == frame
        {
            return Ok(style.clone());
        }
        let style = Arc::new(p.looks.within(p.name, frame, styles)?);
        self.last = Some((p.looks.clone(), p.name, frame.clone(), style.clone()));
        Ok(style)
    }

    /// The text of a block that an exercise prints in its own style, with
    /// its gaps set.
    pub fn passage(
        &mut self,
        plan: &Plan<'a>,
        story: &Plan<'_>,
        id: BlockId,
        style: &mut Arc<ParagraphStyle>,
        worker: &mut Composer,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<Text>> {
        let Some(ex) = plan.exercises.at(id) else { return Ok(None) };
        let looks = self.looks(story, &ex.style)?;
        let locale = &story.main.locale;
        let sheet = plan.exercises.sheet(ex, &ex.style, self.chapter, story.main, locale, looks.clone());
        if !sheet.marks(id.index) {
            return Ok(None);
        }
        Arc::make_mut(style).chip_styles = looks.chips.clone();
        let mut press = Press { plan: story, worker, diagnostics, seen: &mut self.seen };
        sheet.passage(&mut press, id.index, style)
    }
}

/// Title of the chapter that holds a block.
fn title(source: &ParsedChapter, before: usize) -> Option<&str> {
    (0..before).rev().filter_map(|i| source.block(i)).find(|b| b.kind == BlockKind::Heading(1)).map(|b| &*b.text.value)
}

/// Space around one paragraph of a printed run inside its box.
pub(super) fn spaced(p: &Printed, mut style: Arc<ParagraphStyle>, enclosing: &ParagraphStyle) -> Arc<ParagraphStyle> {
    let s = Arc::make_mut(&mut style);
    let tail = if s.after < 0. { s.after } else { s.after.max(s.between) };
    s.after = match (p.last, s.collapse_containers && tail >= 0.) {
        (false, _) => s.between,
        (_, true) => tail.max(enclosing.after),
        _ => tail,
    };
    if !p.first {
        s.before = 0.;
    }
    style
}
