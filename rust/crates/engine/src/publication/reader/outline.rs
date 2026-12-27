//! Separate the author level, accessible rank and navigation depth.
mod typography;
use super::{Book, ExportOptions, css::token};
use crate::{CancellationToken, Result, vdt::Role};
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Outline {
    chapter: Option<usize>,
    last: u8,
    lowered: Vec<(usize, u8)>,
    classes: [bool; 6],
    hidden: bool,
}

impl Outline {
    pub fn record(&mut self, book: &Book<'_>, index: usize) {
        let item = &book.items[index].read;
        let Role::Heading(original) = item.first.role else { return };
        if item.first.object.is_some() || item.text.is_none() && book.section_page(index).is_none() {
            return;
        }
        self.hidden |= item.first.hidden && book.section_page(index).is_none();
        let chapter = item.id.chapter;
        if self.chapter != Some(chapter) {
            self.last = 0;
            self.chapter = Some(chapter);
        }
        let source = original.clamp(1, 6);
        self.last = source.min(self.last + 1);
        if self.last != source {
            self.classes[usize::from(source - 1)] = true;
            self.lowered.push((index, self.last));
        }
    }

    fn rank(&self, index: usize) -> Option<u8> {
        self.lowered.binary_search_by_key(&index, |entry| entry.0).ok().map(|n| self.lowered[n].1)
    }

    /// The element of a heading. One without words, such as a part that only
    /// opens a page, is no heading.
    pub fn tag(&self, index: usize, level: u8, words: &str) -> &'static str {
        if words.trim().is_empty() {
            return "div";
        }
        let rank = self.rank(index).unwrap_or_else(|| level.clamp(1, 6));
        ["h1", "h2", "h3", "h4", "h5", "h6"][usize::from(rank - 1)]
    }

    pub fn classes<'a>(&self, index: usize, book: &'a Book<'_>) -> Classes<'a> {
        let read = &book.items[index].read;
        let Role::Heading(level) = read.first.role else { return Classes::default() };
        let style = read.block.attrs.get("style").filter(|id| book.view.styles().named_headings.contains_key(*id));
        Classes {
            visual: self.rank(index).map(|_| level.clamp(1, 6)),
            style: style.map(String::as_str),
            hidden: read.first.hidden && book.section_page(index).is_none(),
        }
    }

    pub fn css(
        &self,
        out: &mut String,
        book: &Book<'_>,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if self.chapter.is_none() {
            return Ok(());
        }
        if self.hidden {
            // It prints nothing, but navigation leads to it.
            out.push_str(
                ".pt-hidden{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;}\n",
            );
        }
        typography::write(out, book, options, cancel, &self.classes)
    }
}

#[derive(Default)]
pub(super) struct Classes<'a> {
    visual: Option<u8>,
    style: Option<&'a str>,
    hidden: bool,
}

impl Classes<'_> {
    pub fn any(&self) -> bool {
        self.visual.is_some() || self.style.is_some() || self.hidden
    }

    pub fn write(&self, out: &mut String, mut more: bool) -> Result<()> {
        if let Some(level) = self.visual {
            if more {
                out.push(' ');
            }
            write!(out, "pt-hl-{level}")?;
            more = true;
        }
        if let Some(name) = self.style {
            if more {
                out.push(' ');
            }
            token(out, "hs-", name)?;
            more = true;
        }
        if self.hidden {
            out.push_str(if more { " pt-hidden" } else { "pt-hidden" });
        }
        Ok(())
    }
}
