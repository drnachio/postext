//! Source-aware substitution for a heading slot. Never re-expand a token
//! embedded in an authored value.
use super::{Head, Plan};
use crate::{
    Block, BlockId, Error, Part, Result,
    layout::{
        design::Label,
        furniture::{RunningChapter, running_text},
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
}

pub(super) struct Fields<'a> {
    block: &'a Block,
    sources: BTreeMap<String, Range<usize>>,
    chapter: RunningChapter,
    number: &'a str,
    ordinal: Option<u32>,
    styles: &'a crate::Styles,
    subtitle: &'a str,
    date: &'a str,
    prefix: &'a str,
    title: &'a str,
    author: &'a str,
    label: &'a str,
    total: String,
    part: Option<&'a Part>,
}

impl<'a> Fields<'a> {
    pub fn new(
        plan: &'a Plan<'_>,
        id: BlockId,
        head: &Head<'_>,
        label: &'a str,
        total: usize,
        part: Option<&'a Part>,
    ) -> Result<Self> {
        Self::from_source(
            HeadingSource { doc: plan.doc, chapters: plan.chapters, outline: plan.outline, styles: plan.styles },
            id,
            head,
            label,
            total,
            part,
        )
    }
    pub fn from_source(
        plan: HeadingSource<'a>,
        id: BlockId,
        head: &Head<'_>,
        label: &'a str,
        total: usize,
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
        let number = prefix.strip_suffix(sep).unwrap_or(prefix).trim();
        let metadata = plan.doc.metadata();
        let meta = |name: &str| {
            plan.chapters
                .first()
                .and_then(|c| c.front.metadata[name].as_str())
                .or_else(|| metadata[name].as_str())
                .unwrap_or_default()
        };
        Ok(Self {
            block,
            sources,
            chapter,
            prefix,
            number,
            ordinal: plan.outline.heading_values.get(&id).copied(),
            styles: plan.styles,
            title: meta("title"),
            subtitle: meta("subtitle"),
            date: meta("publishDate"),
            author: meta("author"),
            label,
            total: plan.styles.numerals.format(total as i64, "decimal"),
            part,
        })
    }

    /// A logical Word story has no folios. Its existing contract only
    /// exposes numeric transformations of an all-decimal prefix.
    #[cfg(feature = "publication")]
    pub fn logical(mut self) -> Self {
        self.ordinal = self.number.bytes().all(|c| c.is_ascii_digit()).then(|| self.number.parse().ok()).flatten();
        if self.total.is_empty() {
            self.total.push('0');
        }
        self
    }

    pub fn palette(&self, color: &serde_json::Value) -> Option<std::sync::Arc<str>> {
        let id = color["paletteId"].as_str()?;
        self.part?.palette.get(id).cloned()
    }
    pub fn origin(&self, template: &str, marked: bool) -> crate::vdt::HeadingText {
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

    pub fn label(&self, template: &str, default: bool, rich: bool) -> (Label, Option<Range<usize>>) {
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
            if let Some(format) = super::super::design::number_style(field, &self.styles.locale) {
                if !title {
                    source = Some(0..self.block.length.utf16);
                }
                if let Some(n) = self.ordinal {
                    label.literal(&self.styles.numerals.format(n.into(), format));
                }
                continue;
            }
            match field {
                "subtitle" => label.literal(self.subtitle),
                "publishDate" => label.literal(self.date),
                field if field.starts_with("var.") => {
                    let scope = crate::markup::EditionScope::new(&self.styles.settings);
                    label.literal(scope.variable(&field[4..]).unwrap_or_default());
                }
                "titleText" => {
                    label.mapped(&crate::markup::part::printable(&self.block.text), rich);
                    source = title_source(&self.block.text);
                    title = true;
                }
                field if field.starts_with("attr.") => {
                    let key = &field[5..];
                    let raw = self.block.attrs.get(key).map_or("", String::as_str);
                    if let Some(span) = self.sources.get(key) {
                        if template.trim() == &part[before.len()..] {
                            source = Some(span.clone())
                        }
                        if span.len() == raw.encode_utf16().count() {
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
                            self.title,
                            &self.chapter,
                            self.author,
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
