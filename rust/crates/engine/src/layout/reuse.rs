//! Natural paragraphs remain valid independently of placement. The cache
//! belongs to a session with frozen fonts, language data and settings.
use crate::{
    BlockId, Composer, Measures, Paragraph, ParagraphStyle, ParsedChapter, Result, Snapshot, Statistics, markup::Text,
};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(crate) struct Measured {
    pub text: Text,
    pub length: usize,
    pub style: Arc<ParagraphStyle>,
    pub width: f64,
    pub paragraph: Paragraph,
    pub plain_greedy: bool,
}

impl Measured {
    pub(crate) fn new(text: Text, length: usize, style: Arc<ParagraphStyle>, width: f64, paragraph: Paragraph) -> Self {
        let plain_greedy = crate::paragraph::plain_greedy(&text, &style);
        Self { text, length, style, width, paragraph, plain_greedy }
    }
}

/// Scratch index while a job is still allowed to fail. Never mutate the
/// measured entries retained by an older snapshot, even during balancing.
pub(super) struct Working<'a> {
    pub previous: Option<&'a Snapshot>,
    pub measured: Vec<Vec<Option<Arc<Measured>>>>,
    pub sensitive: BTreeSet<BlockId>,
    pub pages: Option<super::flow::Pages>,
    pub restarts: Vec<usize>,
    pub sheets: std::collections::BTreeMap<BlockId, Box<super::SheetPlan>>,
}
impl<'a> Working<'a> {
    pub fn new(chapters: &[Arc<ParsedChapter>], previous: Option<&'a Snapshot>) -> Self {
        Self {
            previous,
            pages: None,
            restarts: Vec::new(),
            sheets: Default::default(),
            measured: chapters.iter().map(|c| vec![None; c.len()]).collect(),
            sensitive: BTreeSet::new(),
        }
    }

    pub fn paragraph(
        &mut self,
        id: BlockId,
        input: Input,
        worker: &mut Composer,
        stats: &mut Statistics,
    ) -> Result<Paragraph> {
        self.measure(id, input, worker, stats, None)
    }

    pub fn measure(
        &mut self,
        id: BlockId,
        input: Input,
        worker: &mut Composer,
        stats: &mut Statistics,
        listing: Option<crate::paragraph::listing::Options<'_>>,
    ) -> Result<Paragraph> {
        let Input { text, length, style, width } = input;
        let slot = &mut self.measured[id.chapter][id.index];
        let cached = slot.as_ref().or_else(|| self.previous?.entry(id)?.measured.as_ref());
        let value = if let Some(record) = cached
            && record.length == length
            && record.width == width
            && (Arc::ptr_eq(&record.style, &style) || record.style == style)
            && record.text == text
            && listing.as_ref().is_none_or(|opt| {
                slot.is_some() || self.previous.and_then(|v| v.block(id)).is_some_and(|b| b == opt.block)
            }) {
            stats.reused_paragraphs += 1;
            record.clone()
        } else {
            let paragraph = if let Some(opts) = &listing {
                worker.listing(opts, &style, width)?
            } else {
                worker.text(&text, length, &style, &Measures::uniform(&width))?
            };
            stats.measured += 1;
            Arc::new(Measured::new(text, length, style, width, paragraph))
        };
        let paragraph = value.paragraph.clone();
        *slot = Some(value);
        Ok(paragraph)
    }
}

pub(super) struct Input {
    pub text: Text,
    pub length: usize,
    pub style: Arc<ParagraphStyle>,
    pub width: f64,
}
