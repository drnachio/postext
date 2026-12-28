//! Notes that stand after the text of their chapter are read there: what
//! they name comes after all that the text names, in the order of the calls.
use super::{Outline, Reader};
use crate::{Block, BlockId, Document, Inline, ParsedChapter, vdt::reference};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The notes that the text has called and that are not printed yet.
pub(super) struct Ends<'a> {
    definitions: BTreeMap<&'a str, usize>,
    called: BTreeSet<Arc<str>>,
    due: Vec<usize>,
}

impl<'a> Ends<'a> {
    pub(super) fn new(chapter: &'a ParsedChapter) -> Self {
        let mut definitions = BTreeMap::new();
        for (i, b) in chapter.blocks().enumerate() {
            if let Some(key) = &b.footnote {
                definitions.entry(key.as_ref()).or_insert(i);
            }
        }
        Self { definitions, called: BTreeSet::new(), due: vec![] }
    }

    pub(super) fn call(&mut self, b: &Block) {
        for span in b.text.spans.iter() {
            if let Inline::Footnote(key) = &span.role
                && self.called.insert(key.clone())
            {
                self.due.extend(self.definitions.get(key.as_ref()));
            }
        }
    }
}

impl Reader<'_> {
    /// The name and the type of a figure or a table, of the book or of the text.
    pub(super) fn names(&self, doc: &Document, key: &str) -> Option<(Arc<str>, String)> {
        let group = |model: &Value| model["typeId"].as_str().unwrap_or("figure").to_owned();
        let known = |key: &str| match doc.resource(key) {
            Some(resource) => Some((resource.id().into(), group(resource.metadata()))),
            None => {
                let (name, block) = self.made.get_key_value(key)?;
                Some((Arc::from(*name), doc.block_resource(block).map_or("figure".into(), |m| group(&m))))
            }
        };
        known(key).or_else(|| known(reference::unprefixed(key)?))
    }

    /// A figure of a paragraph has no paragraph after a note.
    pub(super) fn note(&mut self, doc: &Document, chapter: &ParsedChapter, index: usize) {
        let Some((b, range)) = chapter.block(index).zip(chapter.range(index)) else { return };
        for (n, span) in b.text.spans.iter().enumerate() {
            let Inline::Reference(key) = &span.role else { continue };
            let named = doc.resource(key).or_else(|| doc.resource(reference::unprefixed(key)?));
            if let Some(resource) = named.filter(|r| r.placement(doc, "position") == "paragraph") {
                self.in_notes.record(doc, &resource.id().into(), b, n, range);
            }
        }
    }
}

impl Outline {
    /// A figure or a table that nothing counts is called by its type alone.
    pub(super) fn name_uncounted(&mut self, doc: &Document, (name, group): (Arc<str>, String)) {
        if !self.uncounted.contains_key(&name) {
            let kind = doc.type_for_resource(&group).unwrap_or(&Value::Null);
            self.uncounted.insert(name, self.name_number(kind, "?".into(), 0));
        }
    }

    /// Read the notes that are due, in the order in which they are printed.
    pub(super) fn read_ends<'a>(
        &mut self,
        doc: &Document,
        chapter: &'a ParsedChapter,
        ends: &mut Ends<'a>,
        reader: &mut Reader<'a>,
        headings: &[u32; 6],
    ) {
        for index in ends.due.drain(..) {
            self.read_spans(doc, chapter, BlockId { chapter: chapter.number, index }, reader, headings);
        }
        // A note that the text does not call is not printed and counts nothing.
        for (_, &index) in ends.definitions.iter().filter(|(key, _)| !ends.called.contains(**key)) {
            for span in chapter.block(index).iter().flat_map(|b| b.text.spans.iter()) {
                if let Inline::Reference(key) = &span.role
                    && let Some(named) = reader.names(doc, key.trim_start_matches('#'))
                {
                    self.name_uncounted(doc, named);
                }
            }
        }
    }
}
