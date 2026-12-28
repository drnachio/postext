//! Natural paragraphs remain valid independently of placement. The cache
//! belongs to a session with frozen fonts, language data and settings.
use crate::paragraph::verse::{Stanza, VerseSettings};
use crate::{
    BlockId, Composer, Measures, Paragraph, ParagraphStyle, ParsedChapter, Result, Snapshot, Statistics, markup::Text,
};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

mod trial;
pub(super) use trial::{Limits, Tried};

#[derive(Clone, Debug)]
pub(crate) struct Measured {
    pub text: Text,
    pub length: usize,
    pub style: Arc<ParagraphStyle>,
    pub width: f64,
    pub paragraph: Paragraph,
    pub plain_greedy: bool,
    /// Every letter has its glyph and there is no formula to report.
    pub(super) clean: bool,
    pub(super) opening: Option<Arc<super::opening::Rule>>,
    /// The poem this stanza was set with.
    pub(super) poem: Option<Arc<Poem>>,
    /// The paragraph a line longer and a line shorter, as balancing last
    /// tried it. Each revision that keeps this record asks for them again.
    pub(super) longer: OnceLock<Box<Trial>>,
    pub(super) shorter: OnceLock<Box<Trial>>,
}

/// One attempt to set a paragraph with another number of lines. A missing
/// paragraph means that no tracking within the limit gives them.
#[derive(Clone, Debug)]
pub(super) struct Trial {
    pub limits: Limits,
    pub width: f64,
    pub paragraph: Option<Paragraph>,
}

/// A poem is set as a whole: its longest line places every other one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Poem {
    pub stanzas: Vec<Stanza>,
    pub settings: VerseSettings,
    pub again: Again,
}

/// The poem at the last other measure it was asked for, as in the frame that
/// it goes on in. It says nothing of the poem itself.
#[derive(Default)]
pub(crate) struct Again(std::sync::Mutex<Option<(f64, Arc<[Paragraph]>)>>);
impl Clone for Again {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for Again {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for Again {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Again")
    }
}

impl Measured {
    /// Every stanza of a poem.
    pub(super) fn poem(
        poem: Poem,
        style: &Arc<ParagraphStyle>,
        width: f64,
        worker: &mut Composer,
    ) -> Result<Vec<Arc<Self>>> {
        let set = worker.poem(&poem.stanzas, style, width, &poem.settings)?;
        let poem = Arc::new(poem);
        let record = |(s, p): (&Stanza, Paragraph)| {
            Arc::new(Self::new(s.text.clone(), s.length, style.clone(), width, p).with_poem(poem.clone()))
        };
        Ok(poem.stanzas.iter().zip(set).map(record).collect())
    }
    /// The paragraph prints something and has nothing to report.
    pub(super) fn silent(&self) -> bool {
        let initial = self.paragraph.initial().is_some_and(|i| i.unavailable_family.is_some());
        let clean = self.clean
            || self.paragraph.missing_glyphs() == 0 && {
                let mut told = false;
                super::measure::check_equations(&self.paragraph, |_| told = true);
                !told
            };
        clean && !self.paragraph.substituted && !initial && !self.paragraph.lines.is_empty()
    }
    pub(super) fn with_poem(mut self, poem: Arc<Poem>) -> Self {
        self.plain_greedy = false;
        self.poem = Some(poem);
        self
    }
    /// This stanza in its poem at another measure.
    fn stanza(&self, poem: &Poem, width: f64, worker: &mut Composer) -> Result<Paragraph> {
        let own = |s: &Stanza| s.length == self.length && s.text == self.text;
        let place = poem.stanzas.iter().position(own).filter(|_| (width - self.width).abs() > 1e-8);
        let Some(place) = place else { return Ok(self.paragraph.clone()) };
        let mut again = poem.again.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let set = match &*again {
            Some((at, set)) if *at == width => set.clone(),
            _ => {
                let set: Arc<[_]> = worker.poem(&poem.stanzas, &self.style, width, &poem.settings)?.into();
                *again = Some((width, set.clone()));
                set
            }
        };
        Ok(set.get(place).unwrap_or(&self.paragraph).clone())
    }
    pub(super) fn reflow(
        &self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
    ) -> Result<Paragraph> {
        if let Some(poem) = &self.poem {
            return match measures.widths {
                [width] if measures.indents.is_empty() => self.stanza(poem, *width, worker),
                _ => Ok(self.paragraph.clone()),
            };
        }
        super::opening::set(worker, &self.text, self.length, style, measures, self.opening.as_deref())
    }
    /// The same text with these lines.
    pub(super) fn with_lines(&self, paragraph: Paragraph, width: f64) -> Self {
        let set = Self::new(self.text.clone(), self.length, self.style.clone(), width, paragraph);
        Self { poem: self.poem.clone(), ..set.with_opening(self.opening.clone()) }
    }
    /// Whether these are its lines, in its style.
    pub(super) fn stands(&self, paragraph: &Paragraph, style: &Arc<ParagraphStyle>) -> bool {
        Arc::ptr_eq(&self.paragraph.lines, &paragraph.lines)
            && (Arc::ptr_eq(&self.style, style) || self.style == *style)
    }
    /// The paragraph with a line more or a line less.
    pub(super) fn trial(&self, extra: i8) -> &OnceLock<Box<Trial>> {
        if extra > 0 { &self.longer } else { &self.shorter }
    }
    /// Whether it was set from this input.
    fn answers(&self, input: &Input, opening: Option<&Arc<super::opening::Rule>>) -> bool {
        self.length == input.length
            && self.width == input.width
            && (Arc::ptr_eq(&self.style, &input.style) || self.style == input.style)
            && self.opening.as_ref() == opening
            && self.text == input.text
    }
    pub(super) fn with_opening(mut self, opening: Option<Arc<super::opening::Rule>>) -> Self {
        if self.paragraph.initial().is_some() && opening.as_ref().is_some_and(|cap| cap.has_small_caps()) {
            self.plain_greedy = false;
        }
        self.opening = opening;
        self
    }
    pub(crate) fn new(text: Text, length: usize, style: Arc<ParagraphStyle>, width: f64, paragraph: Paragraph) -> Self {
        let plain_greedy = crate::paragraph::plain_greedy(&text, &style);
        let clean = paragraph.missing_glyphs() == 0
            && !paragraph.lines.iter().flat_map(|l| l.runs.iter()).any(|r| r.equation.is_some());
        Self {
            text,
            length,
            style,
            width,
            paragraph,
            plain_greedy,
            clean,
            opening: None,
            poem: None,
            longer: OnceLock::new(),
            shorter: OnceLock::new(),
        }
    }
}

/// Scratch index while a job is still allowed to fail. Never mutate the
/// measured entries retained by an older snapshot, even during balancing.
pub(super) struct Working<'a> {
    pub previous: Option<&'a Snapshot>,
    /// Blocks of the edited chapter that have another place in it.
    pub moved: Option<Moved>,
    pub measured: Vec<Vec<Option<Arc<Measured>>>>,
    /// What several workers set in a walk that one of them makes again.
    pub ready: Vec<Vec<Option<Arc<Measured>>>>,
    /// How many workers can set paragraphs at the same time.
    pub workers: usize,
    pub influence: BTreeMap<BlockId, crate::vdt::Influence>,
    pub unreserved: bool,
    /// A page or a decision belongs to more than one chapter.
    pub whole: bool,
    /// What each chapter asked of the balancing of the book.
    pub asks: Vec<super::Asks>,
    /// The chapter that first asks for each resource.
    pub seen: BTreeMap<Arc<str>, usize>,
    pub heading_positions: std::collections::BTreeMap<BlockId, super::headings::Location>,
    pub heading_shifted: bool,
    pub tail: Option<super::Tail>,
    pub pages: Option<super::flow::Pages>,
    pub restarts: Vec<usize>,
    /// Ends of the findings of the measures, the placement and the sheets.
    pub steps: [usize; 3],
    // Indices of legacy media reports and their catalog keys for this pass.
    pub media: Vec<(usize, Arc<str>)>,
    pub callout_overflows: Vec<(usize, crate::vdt::CalloutOverflow)>,
    pub sheets: std::collections::BTreeMap<BlockId, super::SheetPlan>,
}
/// The blocks after an edit that adds or removes some.
#[derive(Clone, Copy)]
pub(super) struct Moved {
    chapter: usize,
    /// The first of them before and after the edit.
    from: usize,
    to: usize,
}

impl Moved {
    pub fn between(chapter: usize, old: &ParsedChapter, new: &ParsedChapter) -> Option<Self> {
        if old.len() == new.len() {
            return None;
        }
        let end = (1..=old.len().min(new.len())).take_while(|n| old.block(old.len() - n) == new.block(new.len() - n));
        let same = end.count();
        (same > 0).then_some(Self { chapter, from: old.len() - same, to: new.len() - same })
    }

    /// Rename the blocks of what the last revision knows.
    pub fn rename<T>(&self, map: &mut BTreeMap<BlockId, T>) {
        let id = |index| BlockId { chapter: self.chapter, index };
        let mut tail = map.split_off(&id(self.from));
        map.retain(|k, _| k.chapter != self.chapter || k.index < self.to);
        let mut rest = tail.split_off(&BlockId { chapter: self.chapter + 1, index: 0 });
        map.extend(tail.into_iter().map(|(k, v)| (id(k.index - self.from + self.to), v)));
        map.append(&mut rest);
    }

    pub fn renamed(&self, id: BlockId) -> BlockId {
        if id.chapter == self.chapter && id.index >= self.from {
            return BlockId { index: id.index - self.from + self.to, ..id };
        }
        id
    }
}

impl<'a> Working<'a> {
    /// The place of a block in the last revision.
    fn before(&self, id: BlockId) -> BlockId {
        match self.moved {
            Some(m) if m.chapter == id.chapter && id.index >= m.to => BlockId { index: id.index - m.to + m.from, ..id },
            _ => id,
        }
    }

    pub fn new(chapters: &[Arc<ParsedChapter>], previous: Option<&'a Snapshot>) -> Self {
        Self {
            previous,
            moved: None,
            pages: None,
            restarts: Vec::new(),
            steps: [0; 3],
            media: Vec::new(),
            callout_overflows: Vec::new(),
            sheets: Default::default(),
            workers: 1,
            ready: Vec::new(),
            measured: chapters.iter().map(|c| vec![None; c.len()]).collect(),
            influence: BTreeMap::new(),
            unreserved: false,
            whole: false,
            asks: vec![Default::default(); chapters.len()],
            seen: BTreeMap::new(),
            heading_positions: Default::default(),
            heading_shifted: false,
            tail: None,
        }
    }

    /// For a few chapters of the book, which ask for their room.
    pub fn part(chapters: &[Arc<ParsedChapter>], previous: &'a Snapshot) -> Self {
        Self { measured: vec![Vec::new(); chapters.len()], ..Self::new(&[], Some(previous)) }
    }

    /// The record of a block among those of the walk that is made again.
    fn ready(&self, id: BlockId) -> Option<&Arc<Measured>> {
        self.ready.get(id.chapter)?.get(id.index)?.as_ref()
    }

    /// Whether neither this composition nor the last one has set the poem.
    pub fn unknown(&self, id: BlockId) -> bool {
        self.measured[id.chapter][id.index].is_none()
            && self.previous.and_then(|p| p.entry(self.before(id))?.measured.as_ref()).is_none()
    }

    pub fn enter(&mut self, chapter: usize, blocks: usize) {
        self.measured[chapter].resize(blocks, None);
    }

    /// Set every stanza of a poem whose first paragraph is `first`.
    pub fn poem(
        &mut self,
        first: BlockId,
        poem: Poem,
        (style, width): (&Arc<ParagraphStyle>, f64),
        worker: &mut Composer,
        stats: &mut Statistics,
    ) -> Result<()> {
        let ids = (0..poem.stanzas.len()).map(|n| BlockId { index: first.index + n, ..first });
        let known = |id: BlockId| {
            let slot = self.measured[id.chapter][id.index].as_ref();
            slot.or_else(|| self.previous?.entry(self.before(id))?.measured.as_ref())
        };
        let kept = known(first).and_then(|r| r.poem.as_ref()).filter(|p| ***p == poem).cloned();
        let same = |r: &&Arc<Measured>| {
            r.width == width
                && r.style == *style
                && r.poem.as_ref().zip(kept.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b))
        };
        let records: Option<Vec<_>> = ids.clone().map(|id| known(id).filter(same).cloned()).collect();
        let records = if let Some(records) = records {
            stats.reused_paragraphs += records.len();
            records
        } else {
            stats.measured += poem.stanzas.len();
            let kept = self.ready(first).and_then(|r| r.poem.as_ref()).filter(|p| ***p == poem);
            let same = |r: &&Arc<Measured>| {
                r.width == width
                    && r.style == *style
                    && r.poem.as_ref().zip(kept).is_some_and(|(a, b)| Arc::ptr_eq(a, b))
            };
            match ids.clone().map(|id| self.ready(id).filter(same).cloned()).collect() {
                Some(records) => records,
                None => Measured::poem(poem, style, width, worker)?,
            }
        };
        for (id, record) in ids.zip(records) {
            self.measured[id.chapter][id.index] = Some(record);
        }
        Ok(())
    }

    pub fn paragraph(
        &mut self,
        id: BlockId,
        input: Input,
        worker: &mut Composer,
        stats: &mut Statistics,
    ) -> Result<Paragraph> {
        self.measure(id, input, worker, stats, None, None)
    }

    pub fn measure(
        &mut self,
        id: BlockId,
        input: Input,
        worker: &mut Composer,
        stats: &mut Statistics,
        opening: Option<Arc<super::opening::Rule>>,
        listing: Option<crate::paragraph::listing::Options<'_>>,
    ) -> Result<Paragraph> {
        if let Some(known) = self.known(id, &input, stats, opening.as_ref(), listing.as_ref()) {
            return Ok(known);
        }
        if let Some(record) = self.ready(id).filter(|r| r.answers(&input, opening.as_ref())).cloned() {
            stats.measured += 1;
            let paragraph = record.paragraph.clone();
            self.measured[id.chapter][id.index] = Some(record);
            return Ok(paragraph);
        }
        let Input { text, length, style, width } = input;
        let paragraph = if let Some(opts) = &listing {
            worker.listing(opts, &style, width)?
        } else {
            super::opening::first(worker, &text, length, &style, &Measures::uniform(&width), opening.as_deref())?
        };
        stats.measured += 1;
        let value = Measured::new(text, length, style, width, paragraph).with_opening(opening);
        let paragraph = value.paragraph.clone();
        self.measured[id.chapter][id.index] = Some(Arc::new(value));
        Ok(paragraph)
    }

    /// The paragraph of an earlier pass or revision, set in the same way.
    pub fn known(
        &mut self,
        id: BlockId,
        input: &Input,
        stats: &mut Statistics,
        opening: Option<&Arc<super::opening::Rule>>,
        listing: Option<&crate::paragraph::listing::Options<'_>>,
    ) -> Option<Paragraph> {
        let before = self.before(id);
        let slot = &mut self.measured[id.chapter][id.index];
        let record = slot.as_ref().or_else(|| self.previous?.entry(before)?.measured.as_ref())?;
        let same = record.answers(input, opening)
            && listing.is_none_or(|opt| {
                slot.is_some() || self.previous.and_then(|v| v.block(before)).is_some_and(|b| b == opt.block)
            });
        if !same {
            return None;
        }
        stats.reused_paragraphs += 1;
        let record = record.clone();
        let paragraph = record.paragraph.clone();
        *slot = Some(record);
        Some(paragraph)
    }
}

pub(super) struct Input {
    pub text: Text,
    pub length: usize,
    pub style: Arc<ParagraphStyle>,
    pub width: f64,
}
