//! Source-aware substitution for a heading slot. Never re-expand a token
//! embedded in an authored value.
use super::{Head, Plan};
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, Error, Part, Result,
    article::Front,
    layout::{
        design::{Label, art::Source},
        furniture::{Extent, RunningChapter, running_text},
    },
    markup::Text,
};
use std::collections::BTreeMap;
use std::ops::Range;

/// Inputs available before composition. Logical and placed headings
/// must share their source intervals, numbering and substitution rules.
#[derive(Clone, Copy)]
pub(crate) struct HeadingSource<'a> {
    pub doc: &'a crate::Document,
    pub chapters: &'a [std::sync::Arc<crate::ParsedChapter>],
    pub outline: &'a crate::layout::Outline,
    pub styles: &'a crate::Styles,
    /// The folio of each block, for a title that refers to a page.
    pub labels: Option<&'a crate::layout::Labels>,
}

pub(super) struct Fields<'a> {
    block: &'a Block,
    heading: std::borrow::Cow<'a, Text>,
    sources: BTreeMap<String, Range<usize>>,
    chapter: RunningChapter,
    number: &'a str,
    ordinal: Option<u32>,
    styles: &'a crate::Styles,
    prefix: &'a str,
    front: Front<'a>,
    label: &'a str,
    total: crate::layout::furniture::PageTotals,
    part: Option<&'a Part>,
    /// Set for the design of a box, whose title and text are its own.
    pub words: Option<super::boxes::Words<'a>>,
}

impl<'a> Plan<'a> {
    pub(in crate::layout) fn headings(&self) -> HeadingSource<'a> {
        HeadingSource {
            doc: self.doc,
            chapters: self.chapters,
            outline: self.outline,
            styles: self.styles,
            labels: Some(self.labels),
        }
    }
}

impl<'a> Fields<'a> {
    pub fn new(
        plan: &'a Plan<'_>,
        id: BlockId,
        head: &Head<'_>,
        label: &'a str,
        total: Extent,
        part: Option<&'a Part>,
    ) -> Result<Self> {
        Self::from_source(plan.headings(), id, head, label, total, part)
    }
    pub fn from_source(
        plan: HeadingSource<'a>,
        id: BlockId,
        head: &Head<'_>,
        label: &'a str,
        total: Extent,
        part: Option<&'a Part>,
    ) -> Result<Self> {
        let c = &plan.chapters[id.chapter];
        let block = c.block(id.index).ok_or(Error::InvalidPosition)?;
        let mut sources = BTreeMap::new();
        if !block.attrs.is_empty() {
            let input = &plan.doc.chapter(id.chapter).ok_or(Error::InvalidPosition)?.source;
            let mut range = c.range(id.index).ok_or(Error::InvalidPosition)?;
            let base = range.start.utf16;
            range.end = c.range(id.index + 1).map_or_else(|| input.len(), |r| r.start);
            for (name, src) in crate::composed::attributes(input, range, block)? {
                sources.insert(name, src.start.utf16 - base..src.end.utf16 - base);
            }
        }
        let chapter = plan.outline.chapters.range(..=id).next_back().map(|(_, c)| c.clone()).unwrap_or_default();
        let prefix = plan.outline.prefixes.get(&id).map_or("", String::as_str);
        let sep = head.property("numberSeparator").as_str().unwrap_or(" ");
        let heading = plan.outline.title(id, block);
        let number = if std::ptr::eq(heading, &block.text) {
            prefix.strip_suffix(sep).unwrap_or(prefix)
        } else {
            &heading.value
        }
        .trim();
        // A design repeats the title as the heading prints it.
        let mut heading = plan.outline.resolved_heading(heading, plan.labels);
        if head.property("textTransform") == "uppercase" {
            heading = std::borrow::Cow::Owned(heading.in_capitals());
        }
        Ok(Self {
            block,
            heading,
            sources,
            chapter,
            prefix,
            number,
            ordinal: plan.outline.heading_values.get(&id).copied(),
            styles: plan.styles,
            front: Front::new(plan.doc, plan.chapters.first().map(AsRef::as_ref), &plan.styles.locale),
            label,
            total: crate::layout::furniture::PageTotals::new(plan.styles, total),
            part,
            words: None,
        })
    }

    /// A logical Word story has no folios. Its existing contract only
    /// exposes numeric transformations of an all-decimal prefix.
    #[cfg(feature = "publication")]
    pub fn logical(mut self) -> Self {
        self.ordinal = self.number.bytes().all(|c| c.is_ascii_digit()).then(|| self.number.parse().ok()).flatten();
        if self.total.book.is_empty() {
            self.total.book.push('0');
        }
        self
    }
}

impl Source for Fields<'_> {
    fn palette(&self, color: &serde_json::Value) -> Option<std::sync::Arc<str>> {
        let id = color["paletteId"].as_str()?;
        self.part?.palette.get(id).cloned()
    }
    fn origin(&self, template: &str, marked: bool) -> crate::vdt::HeadingText {
        use crate::vdt::HeadingText;
        if template.contains("{titleText}") {
            return HeadingText::Title;
        }
        let template = template.trim();
        for part in template.split_inclusive('}') {
            let Some((before, key)) = part.strip_suffix('}').and_then(|s| s.rsplit_once("{attr.")) else { continue };
            if !key.as_bytes().first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                || !key.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            {
                continue;
            }
            if self.block.attrs.get(key).is_some_and(|s| !s.trim().is_empty()) {
                return if part == template && before.is_empty() {
                    HeadingText::Attribute { key: key.into(), marked }
                } else {
                    HeadingText::Composite
                };
            }
        }
        HeadingText::Generated
    }

    fn label(&self, template: &str, default: bool, rich: bool) -> (Label, Option<Range<usize>>) {
        let mut label = Label::default();
        let mut source = None;
        let mut title = false;
        if default {
            label.literal(self.prefix)
        }
        for part in template.split_inclusive('}') {
            let Some((before, field)) = part.strip_suffix('}').and_then(|s| s.rsplit_once('{')) else {
                label.escaped(part, None);
                continue;
            };
            label.escaped(before, None);
            if let Some(text) = self.words.as_ref().and_then(|w| w.field(field)) {
                label.literal(&text);
                continue;
            }
            if let Some(value) = super::super::design::number_field(field, self.ordinal.map(i64::from), self.styles) {
                if !title {
                    source = Some(0..self.block.length.utf16);
                }
                label.literal(&value);
                continue;
            }
            match field {
                field if field.starts_with("var.") => {
                    let scope = crate::markup::EditionScope::new(&self.styles.settings);
                    label.literal(scope.variable(&field[4..]).unwrap_or_default());
                }
                "titleText" => {
                    let own = if rich {
                        std::borrow::Cow::Borrowed(self.heading.as_ref())
                    } else {
                        crate::markup::part::without_chips(&self.heading)
                    };
                    label.mapped(&crate::markup::part::printable(&own), rich);
                    source = title_source(&own);
                    title = true;
                }
                field if field.starts_with("attr.") => {
                    let key = &field[5..];
                    // What the heading does not say, the one that opens its chapter
                    // may.
                    let own = self.block.attrs.get(key).or_else(|| self.chapter.attrs.get(key));
                    let raw = own.map_or("", String::as_str);
                    if let Some(span) = self.sources.get(key) {
                        if template.trim() == &part[before.len()..] {
                            source = Some(span.clone())
                        }
                        if span.len() == raw.utf16_len() {
                            label.escaped(raw, Some(span.start))
                        } else {
                            label.escaped(raw, None)
                        }
                    } else {
                        label.escaped(raw, None)
                    }
                }
                _ => {
                    if !title && matches!(field, "chapterNumber" | "chapterTitle" | "number") {
                        source = Some(0..self.block.length.utf16);
                    }
                    match field {
                        "number" => label.literal(self.number),
                        "pageLabel" => label.literal(self.label),
                        _ => label.literal(&running_text(
                            &part[before.len()..],
                            self.label,
                            &self.total,
                            &self.front,
                            &self.chapter,
                            self.part,
                        )),
                    }
                }
            }
        }
        if rich {
            label.rich();
        }
        (label, source)
    }
}

fn title_source(text: &Text) -> Option<Range<usize>> {
    text.original_range(0..text.units())
}
