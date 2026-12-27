//! Pull quotes: boxes that say again some words of the chapter. A screen
//! reader has them once, where the text has them.
use super::{Reader, Xml, css::token, flow::close, opening::Piece};
use crate::{
    BlockId, BlockKind, Result,
    vdt::{Callout, GeneratedKind, Location, Role},
};
use std::{collections::BTreeMap, fmt::Write};
use unicode_normalization::UnicodeNormalization;

/// The letters of a text, without its signs, spaces and capitals.
fn letters(text: &str) -> String {
    text.nfkc().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect()
}

/// Whether the text has these words, in order. A few can be there by chance,
/// and an ellipsis stands for words left out.
fn echoes(words: &str, text: &str) -> bool {
    let words = words.replace("...", "…");
    let runs: Vec<_> = words.split('…').map(letters).filter(|run| !run.is_empty()).collect();
    if runs.iter().map(|run| run.chars().count()).sum::<usize>() < 20 {
        return false;
    }
    let mut rest = text;
    runs.iter().all(|run| {
        let found = rest.find(run.as_str());
        rest = &rest[found.map_or(0, |at| at + run.len())..];
        found.is_some()
    })
}

/// What a box is for a reader.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Aside {
    /// The box of an exercise, which has a group of its own around it.
    Exercise,
    /// A quote with words that the text does not have.
    Quote,
    /// A quote of the text.
    Echo,
}

impl Aside {
    pub fn role(self) -> &'static str {
        match self {
            Self::Exercise => r#" role="none""#,
            Self::Quote => r#" role="note" epub:type="pullquote""#,
            Self::Echo => r#" role="doc-pullquote" epub:type="pullquote" aria-hidden="true""#,
        }
    }
}

fn named(frame: &Callout) -> bool {
    let id: String = frame.style.to_lowercase().chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect();
    id.contains("pullquote")
}

/// A box that the exercises make: a bank of words or a list of solutions.
pub(super) type Made<'a> = Option<(BlockId, &'a str)>;

impl<'a> Reader<'a> {
    /// The box that stands around an item and is not an item itself.
    fn made(&self, i: usize) -> Option<(BlockId, &'a Callout)> {
        let read = &self.book.items[i].read;
        if !matches!(read.first.generated.as_ref()?.kind, GeneratedKind::Exercise(_)) {
            return None;
        }
        let at = read.location;
        let page = self.book.view.page(at.page)?;
        let fragment = page.fragments.get(at.fragment)?.parent?;
        let f = page.fragments.get(fragment)?;
        let frame = f.callout.as_ref().filter(|c| !c.style.starts_with("__postext-span"))?;
        let own = self.book.locate(f, Location { page: at.page, fragment });
        let written = own.is_some_and(|n| self.book.items[n].read.first.callout.is_some());
        (!written).then_some((f.block, frame))
    }
    /// The title of such a box on a page, over the first thing in it.
    pub(super) fn made_title(&self, at: Location) -> Vec<Piece<'_>> {
        let find = || {
            let page = self.book.view.page(at.page)?;
            let q = page.fragments.get(at.fragment)?.parent?;
            let f = page.fragments.get(q).filter(|f| f.callout.is_some() && f.first_line == 0)?;
            let own = self.book.locate(f, Location { page: at.page, fragment: q });
            let first = page.fragments.iter().position(|f| f.parent == Some(q)) == Some(at.fragment);
            (own.is_none() && first).then(|| f.positioned_lines().skip(f.lines.len()).map(Piece::from).collect())
        };
        find().unwrap_or_default()
    }
    pub(super) fn leave_made(
        &self,
        out: &mut String,
        stack: &mut Vec<&'static str>,
        made: &mut Made<'a>,
        i: Option<usize>,
    ) {
        let next = i.and_then(|i| self.made(i)).map(|(id, frame)| (id, &*frame.style));
        if made.is_some() && *made != next {
            close(out, stack, 0);
            out.push_str("</aside>\n");
            *made = None;
        }
    }
    pub(super) fn enter_made(
        &self,
        out: &mut String,
        stack: &mut Vec<&'static str>,
        made: &mut Made<'a>,
        i: usize,
    ) -> Result<()> {
        let Some((id, frame)) = self.made(i).filter(|_| made.is_none()) else { return Ok(()) };
        close(out, stack, 0);
        out.push_str(r#"<aside role="note" class="pt-callout "#);
        token(out, "pt-callout-", &frame.style)?;
        out.push_str("\">");
        let title: Vec<_> = frame.header.iter().map(|line| super::opening::copy_text(line).trim()).collect();
        if !title.is_empty() {
            writeln!(out, r#"<p class="pt-callout-title">{}</p>"#, Xml(&title.join(" ")))?;
        }
        *made = Some((id, &frame.style));
        Ok(())
    }
}

impl Reader<'_> {
    /// The boxes of a chapter that are not plain notes, by their item.
    pub(super) fn boxes(&self, chapter: usize) -> BTreeMap<usize, Aside> {
        let items = || self.book.chapters[chapter].clone().map(|i| (i, &self.book.items[i].read));
        let (mut out, mut last) = (BTreeMap::new(), None);
        // The text of each box, none if it has more than paragraphs.
        let mut boxes: BTreeMap<_, (usize, Option<String>)> = BTreeMap::new();
        for (i, read) in items() {
            let Some(frame) = &read.first.callout else { continue };
            // The first box of an exercise is the exercise.
            let task = self.book.view.exercises().at(read.id).filter(|_| self.answers()).map(|e| e.id);
            let first = task.is_some() && last != task;
            last = task;
            if first || frame.style.starts_with("__postext-ex-") {
                out.insert(i, Aside::Exercise);
                continue;
            }
            if named(frame) {
                out.insert(i, Aside::Quote);
            }
            let titled = frame.header.iter().any(|line| !letters(line.text()).is_empty());
            boxes.insert(read.id, (i, (!titled).then(String::new)));
        }
        if !self.epub || boxes.is_empty() {
            return out;
        }
        let mut body = String::new();
        for (_, read) in items() {
            let words = read.text.filter(|_| read.first.object.is_none()).map_or("", |t| &t.value);
            if let Some((_, own)) = read.parent.and_then(|id| boxes.get_mut(&id)) {
                let plain = read.first.callout.is_none()
                    && read.first.object.is_none()
                    && matches!(read.block.kind, BlockKind::Paragraph | BlockKind::Quote);
                match own {
                    Some(text) if plain => {
                        text.push_str(words);
                        text.push(' ');
                    }
                    _ => *own = None,
                }
            } else if read.parent.is_none() && !matches!(read.first.role, Role::Note(_)) {
                body.push_str(words);
                body.push(' ');
            }
        }
        let body = letters(&body);
        for (i, words) in boxes.into_values() {
            if words.is_some_and(|words| echoes(&words, &body)) {
                out.insert(i, Aside::Echo);
            }
        }
        out
    }
}
