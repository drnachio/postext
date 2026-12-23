//! Separate the author level, accessible rank and navigation depth.
mod typography;
use super::{Book, ExportOptions, N, assets::family};
use crate::{CancellationToken, Result, vdt::Role};
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Outline {
    chapter: Option<usize>,
    last: u8,
    lowered: Vec<(usize, u8)>,
    classes: [bool; 6],
}

impl Outline {
    pub fn record(&mut self, book: &Book<'_>, index: usize) {
        let item = &book.items[index].read;
        let Role::Heading(original) = item.first.role else { return };
        if item.first.object.is_some() || item.text.is_none() && book.section_page(index).is_none() {
            return;
        }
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

    pub fn tag(&self, index: usize, level: u8) -> &'static str {
        let rank = self.rank(index).unwrap_or_else(|| level.clamp(1, 6));
        ["h1", "h2", "h3", "h4", "h5", "h6"][usize::from(rank - 1)]
    }

    pub fn classes<'a>(&self, index: usize, book: &'a Book<'_>) -> Classes<'a> {
        let read = &book.items[index].read;
        let Role::Heading(level) = read.first.role else { return Classes::default() };
        let style = read.block.attrs.get("style").filter(|id| book.view.styles().named_headings.contains_key(*id));
        Classes { visual: self.rank(index).map(|_| level.clamp(1, 6)), style: style.map(String::as_str) }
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
        typography::write(out, book, options, cancel, &self.classes)
    }
}

#[derive(Default)]
pub(super) struct Classes<'a> {
    visual: Option<u8>,
    style: Option<&'a str>,
}

impl Classes<'_> {
    pub fn any(&self) -> bool {
        self.visual.is_some() || self.style.is_some()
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
            name_class(out, name)?;
        }
        Ok(())
    }
}

// Use the same token for the selector and the element. In particular
// punctuation and non-ASCII input cannot escape a CSS or XML context.
fn name_class(out: &mut String, name: &str) -> Result<()> {
    out.push_str("hs-");
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
            out.push(c);
        } else {
            write!(out, "_{:x}", u32::from(c))?;
        }
    }
    Ok(())
}
