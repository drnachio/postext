//! What the outline makes of the lists of a book before it has pages: the
//! rows of its indexes and glossaries, the works it cites and the notes that
//! a citation style writes.
use super::{IndexRow, Listing, Outline, headings::HeadingSource};
use crate::{
    Block, BlockId, CancellationToken, Document, HeadingSection, ParsedChapter, Result, Styles, markup::Text,
    vdt::Generated,
};
use std::sync::Arc;

/// A mark of an index in the text.
pub(crate) struct Marked<'a> {
    /// The source position it stands at, in UTF-16 units of its chapter.
    pub at: i64,
    pub index: &'a str,
    /// Its terms from the main one down, as written.
    pub path: &'a [String],
    pub main: bool,
    pub see: Option<&'a str>,
    pub also: Option<&'a str>,
}

impl Outline {
    /// The count of a heading, in the digits of the book.
    pub(crate) fn heading_number(&self, id: BlockId, styles: &Styles) -> Option<String> {
        self.heading_values.get(&id).map(|&n| styles.numerals.format(n.into(), "decimal"))
    }

    /// The styled section that holds what follows a heading. A part has
    /// none until a heading opens one.
    pub(crate) fn enter(&self, current: &mut Option<Arc<HeadingSection>>, id: BlockId, level: Option<u8>) {
        match level {
            Some(level) => self.transition(current, id, level),
            None => *current = None,
        }
    }

    pub(crate) fn listing(
        &self,
        (doc, chapters, styles): (&Document, &[Arc<ParsedChapter>], &Styles),
        id: BlockId,
        cancel: &CancellationToken,
    ) -> Result<Option<Listing>> {
        Listing::read(HeadingSource { doc, chapters, outline: self, styles }, id, cancel)
    }

    /// The rows of the index that a directive prints.
    pub(crate) fn index_rows(&self, doc: &Document, b: &Block) -> Vec<IndexRow> {
        let name = b.attrs.get("index").map_or("", |s| s.trim());
        self.indexes.get(name).map(|index| index.rows(doc, self)).unwrap_or_default()
    }

    /// The marks of the printed indexes in a block, in the order of the text.
    pub(crate) fn index_marks(&self, id: BlockId) -> impl Iterator<Item = Marked<'_>> {
        let from = self.marks.partition_point(|m| m.block < id);
        let own = self.marks[from..].iter().take_while(move |m| m.block == id);
        own.filter(|m| self.indexes.contains_key(&m.index) && !m.path.is_empty()).map(|m| Marked {
            at: m.anchor,
            index: &m.index,
            path: &m.path,
            main: m.main,
            see: m.see.as_deref(),
            also: m.also.as_deref(),
        })
    }

    /// The words that send the reader of an index to another entry.
    pub(crate) fn index_words(&self, name: &str) -> Option<(&str, &str)> {
        self.indexes.get(name).map(|index| index.words())
    }

    pub(crate) fn glossary_rows(&self, doc: &Document, id: BlockId) -> Vec<Text> {
        self.glossary.as_ref().map(|g| g.rows(doc, self, id)).unwrap_or_default()
    }

    /// The outline with its citations as this edition prints them, when it
    /// has any. The notes that their style writes are among its notes.
    #[cfg(feature = "csl")]
    pub(crate) fn printing_citations(
        &self,
        doc: &Document,
        chapters: &[Arc<ParsedChapter>],
        styles: &Styles,
        cancel: &CancellationToken,
    ) -> Result<Option<Self>> {
        if !self.may_cite(doc, chapters) {
            return Ok(None);
        }
        let mut own = Self::build(doc, chapters, styles);
        if let Some(known) = self.citations.get() {
            let _ = own.citations.set(known.clone());
        }
        own.prepare_citations(doc, chapters, styles, cancel)?;
        Ok(Some(own))
    }

    /// The works listed before a block, or after the last one of a chapter.
    #[cfg(feature = "csl")]
    pub(crate) fn works(&self, id: BlockId, before: bool) -> &[Arc<Generated>] {
        self.citation_pages.as_ref().and_then(|c| c.lists.get(&(id, before))).map_or(&[], Vec::as_slice)
    }

    /// The type of those lists.
    #[cfg(feature = "csl")]
    pub(crate) fn works_look(&self, styles: &Styles) -> Result<crate::ParagraphStyle> {
        super::cited::entries(styles, self.citation_pages.as_ref().map_or(0, |c| c.label_width))
    }

    /// What stands for the citation in one run of a block, and the note that
    /// it calls.
    #[cfg(feature = "csl")]
    pub(crate) fn cited(&self, id: BlockId, span: usize) -> Option<(&Text, Option<&Generated>)> {
        let pages = self.citation_pages.as_ref()?;
        let text = pages.changes.get(&id)?.get(&span)?;
        let note = pages.calls.get(&(id, span)).and_then(|key| pages.notes.get(&(id.chapter, key.clone())));
        Some((text, note.map(AsRef::as_ref)))
    }
}
