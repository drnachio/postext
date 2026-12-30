//! Text assembled from pieces of authored text and words of the engine.
//! Every piece keeps its place in the owning block, so a caret or a link
//! still finds the manuscript through a printed label or a blank.
use super::{Attributes, Block, BlockKind, Inline, Marks, Text, text::Builder};
use crate::Offset;
use std::{ops::Range, sync::Arc};

/// Character that stands for an inline label.
const LABEL: &str = "\u{e1a0}";

impl Block {
    /// A container fence that exists only in the printed flow.
    pub(crate) fn fence(name: &str, open: bool, attrs: Attributes) -> Self {
        let name = Arc::from(name);
        let kind = if open { BlockKind::Begin(name) } else { BlockKind::End(name) };
        Self { attrs, ..Self::new(kind, Offset::default()) }
    }
}

#[derive(Default)]
pub(crate) struct Strip {
    out: Builder,
    map: Vec<usize>,
    detached: bool,
    editing: bool,
}

impl Strip {
    /// Text without a place of its own in the manuscript.
    pub fn detached() -> Self {
        Self { detached: true, ..Self::default() }
    }
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }
    pub fn object(&mut self, text: &str, role: Inline, attrs: &Attributes, marks: &Marks, source: Range<usize>) {
        let source = if self.detached { 0..0 } else { source };
        self.out.push(text, source.start, marks, role, attrs, Some(source.clone()));
        self.map.resize(self.map.len() + Offset::len_of(text).utf16, source.start);
    }
    /// Words of the engine at a place of the source.
    pub fn say(&mut self, text: &str, at: usize, bold: bool) {
        self.object(text, Inline::Text, &Attributes::new(), &Marks { bold, ..Marks::default() }, at..at);
    }
    pub fn tab(&mut self, at: usize) {
        self.object("\t", Inline::Tabs(1), &Attributes::new(), &Marks::default(), at..at);
    }
    /// An inline label in a chip style.
    pub fn chip(&mut self, label: &str, attrs: &Attributes, marks: &Marks, source: Range<usize>) {
        self.object(LABEL, Inline::Object("chip".into(), label.into()), attrs, marks, source);
    }
    /// An inline picture or glyph, read by its alternative text.
    pub fn symbol(&mut self, alt: &str, attrs: &Attributes, at: usize) {
        self.object("\u{2064}", Inline::Object("icon".into(), alt.into()), attrs, &Marks::default(), at..at);
    }
    /// Part of an authored text. `replace` may set a run in another way.
    pub fn quote(
        &mut self,
        text: &Text,
        range: Range<usize>,
        bold: bool,
        mut replace: impl FnMut(&mut Self, &super::Span, &str, Range<usize>) -> bool,
    ) {
        self.editing |= text.editing && !self.detached;
        for (span, value) in text.runs() {
            let (from, to) = (span.range.start.max(range.start), span.range.end.min(range.end));
            if from >= to {
                continue;
            }
            let source = text.original_range(from..to).unwrap_or_default();
            if replace(self, span, value, source.clone()) {
                continue;
            }
            let mut marks = span.marks.clone();
            marks.bold |= bold && !matches!(&span.role, Inline::Object(name, _) if name.as_ref() == "chip");
            let byte = |unit: usize| crate::source::byte_of(value, unit - span.range.start).unwrap_or(value.len());
            let part = &value[byte(from)..byte(to)];
            if self.detached {
                self.object(part, span.role.clone(), &span.attrs, &marks, 0..0);
                continue;
            }
            let first = text.original(from).unwrap_or(source.start);
            let replacement = span.replacement.clone();
            self.out.push(part, first, &marks, span.role.clone(), &span.attrs, replacement);
            self.map.extend((from..to).map(|unit| text.original(unit).unwrap_or(first)));
        }
    }
    pub fn append_part(&mut self, text: &Text, range: Range<usize>, bold: bool) {
        self.quote(text, range, bold, |_, _, _, _| false);
    }
    /// Append a finished piece, its marks kept, at its own places.
    pub fn append(&mut self, text: &Text) {
        self.append_part(text, 0..text.units(), false);
    }
    pub fn finish(self) -> Text {
        let mut text = self.out.finish();
        text.set_map(self.map.into_iter());
        text.editing = self.editing;
        text
    }
}
