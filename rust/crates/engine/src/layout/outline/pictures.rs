//! A paragraph placement adds an occurrence to the body, while the
//! original chapter keeps every authored block and source index.
use super::Outline;
use crate::{Block, BlockId, BlockKind, Diagnostic, Document, ParsedChapter, SourceRange};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) enum BodyBlock<'a> {
    Authored(&'a Block),
    Picture(&'a Arc<str>),
}

#[derive(Default)]
pub(super) struct Pictures {
    omitted: usize,
    pub(super) placed: BTreeSet<Arc<str>>,
    pub(super) after: BTreeMap<BlockId, Vec<Arc<str>>>,
}

impl Pictures {
    pub(super) fn drop_directive(&mut self, b: &Block) -> bool {
        if self.omits(b) {
            self.omitted += 1;
            return true;
        }
        false
    }

    fn omits(&self, b: &Block) -> bool {
        matches!(&b.kind, BlockKind::Resource(key) if self.placed.contains(key))
    }

    pub(super) fn add(&mut self, key: &Arc<str>, site: impl FnOnce() -> BlockId) -> Option<BlockId> {
        if !self.placed.insert(key.clone()) {
            return None;
        }
        let id = site();
        self.after.entry(id).or_default().push(key.clone());
        Some(id)
    }
}

impl Outline {
    pub(in crate::layout) fn body_len(&self, chapters: &[Arc<ParsedChapter>]) -> usize {
        chapters.iter().map(|c| c.len()).sum::<usize>() - self.pictures.omitted + self.pictures.placed.len()
    }

    /// Walk authored blocks and their inserted pictures in reading order.
    /// The cursor visits each insertion site once. Both the uncomposed
    /// manuscript and the measured flow use this sequence.
    pub(crate) fn body<'a>(&'a self, chapter: &'a ParsedChapter) -> impl Iterator<Item = (usize, BodyBlock<'a>)> {
        self.body_from(chapter, 0)
    }

    /// The same from a block on.
    pub(crate) fn body_from<'a>(
        &'a self,
        chapter: &'a ParsedChapter,
        start: usize,
    ) -> impl Iterator<Item = (usize, BodyBlock<'a>)> {
        let first = BlockId { chapter: chapter.number, index: start };
        let last = BlockId { index: chapter.len(), ..first };
        let mut after = self.pictures.after.range(first..last).peekable();
        (start..chapter.len()).filter_map(|i| Some((i, chapter.block(i)?))).flat_map(move |(i, b)| {
            let original = (!self.pictures.omits(b)).then_some((i, BodyBlock::Authored(b)));
            let images = if after.peek().is_some_and(|(site, _)| site.index == i) {
                after.next().unwrap().1.as_slice()
            } else {
                &[]
            };
            original.into_iter().chain(images.iter().map(move |key| (i, BodyBlock::Picture(key))))
        })
    }
}

/// Built at most once for a chapter with a qualifying body citation.
/// Keep only the outermost callout or text group, even when nested.
pub(super) struct Groups {
    ranges: Vec<(usize, usize)>,
    through: usize,
}
impl Groups {
    pub(super) fn new(chapter: &ParsedChapter) -> Self {
        let mut ranges = vec![];
        let mut depth = 0usize;
        let mut outer = None;
        for (i, b) in chapter.blocks().enumerate() {
            match &b.kind {
                BlockKind::Begin(name) => {
                    if outer.is_none() && matches!(name.as_ref(), "callout" | "paragraphs" | "columns") {
                        outer = Some((depth, i));
                    }
                    depth += 1;
                }
                BlockKind::End(_) => {
                    depth = depth.saturating_sub(1);
                    if let Some((at, start)) = outer
                        && at == depth
                    {
                        ranges.push((start, i));
                        outer = None;
                    }
                }
                _ => {}
            }
        }
        Self { ranges, through: 0 }
    }

    fn end(&self, i: usize) -> Option<usize> {
        let at = self.ranges.partition_point(|&(_, end)| end < i);
        self.ranges.get(at).filter(|&&(start, _)| start <= i).map(|&(_, end)| end)
    }

    pub(super) fn anchor(&mut self, chapter: &ParsedChapter, mut i: usize) -> BlockId {
        // Citations arrive in source order. Two items of the same
        // list share its last block, even when both cite many images.
        if i < self.through {
            i = self.through;
        } else if let Some(end) = self.end(i) {
            i = end;
        } else {
            // These rules can chain. A heading can introduce a list,
            // another heading or text interrupted by display equations.
            while let Some(next) = chapter.block(i + 1) {
                match &chapter.block(i).unwrap().kind {
                    BlockKind::Heading(_) if !matches!(next.kind, BlockKind::End(_)) => {
                        i += 1;
                        if let Some(end) = self.end(i) {
                            i = end;
                            break;
                        }
                    }
                    BlockKind::ListItem(..) if matches!(next.kind, BlockKind::ListItem(..)) => i += 1,
                    _ if matches!(next.kind, BlockKind::Math(_))
                        && chapter.block(i + 2).is_some_and(|b| b.continues) =>
                    {
                        i += 2
                    }
                    _ => break,
                }
            }
        }
        self.through = i;
        BlockId { chapter: chapter.number, index: i }
    }
}

// Notes are separate stories. Their first reference is reportable
// only after checking the whole body for a placement of the resource.
#[derive(Default)]
pub(super) struct InNotes {
    seen: BTreeSet<Arc<str>>,
    first: Vec<(Arc<str>, SourceRange)>,
}

impl InNotes {
    pub(super) fn record(&mut self, doc: &Document, key: &Arc<str>, b: &Block, n: usize, range: SourceRange) {
        if !self.seen.insert(key.clone()) {
            return;
        }
        let span = &b.text.spans[n];
        let start = b.text.original(span.range.start).unwrap_or(0);
        let end = b
            .text
            .original(span.range.end)
            .filter(|&next| span.range.end < b.text.units() && next > start)
            .unwrap_or(b.length.utf16);
        self.first.push((key.clone(), range.units(doc, start..end).unwrap_or(range)));
    }

    pub(super) fn finish(self, outline: &mut Outline) {
        for (key, range) in self.first {
            if !outline.explicit.contains(&key) && !outline.pictures.placed.contains(&key) {
                outline.diagnostics.push(
                    Diagnostic::warning(
                        "paragraphCitedInNote",
                        format!("a note is the only citation of {key}, which needs a paragraph in the body"),
                    )
                    .with("resourceId", key.as_ref())
                    .at(range),
                );
            }
        }
    }
}
