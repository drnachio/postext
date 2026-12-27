//! Poems of a flowing publication, a line for each written line: with its
//! indent, the place of its turnovers and the number that print sets beside
//! it, or the two halves of a classical bayt in columns of their own.
use super::{N, Reader, Xml, css::ratio};
use crate::{
    Result,
    layout::{Verse, verse_rows},
    markup::Text,
    paragraph::verse::VerseSettings,
    publication::book::Book,
    utf16::Utf16 as _,
    vdt::{Decoration, DecorationSource, Role},
};
use std::{collections::BTreeMap, fmt::Write, ops::Range, sync::Arc};

/// The numbers of the lines of the poems, by the item and the place in its
/// text where the line starts.
#[derive(Default)]
pub(super) struct Numbers(BTreeMap<(usize, usize), Arc<str>>);

impl Numbers {
    pub fn new(book: &Book<'_>) -> Self {
        let mut out = BTreeMap::new();
        for page in book.view.pages() {
            let marks = page.decorations.iter().zip(page.decoration_sources.iter());
            for (mark, _) in marks.filter(|(_, s)| **s == DecorationSource::LineNumber) {
                let Decoration::Text(mark) = mark else { continue };
                let baseline = mark.bounds.y + mark.line.baseline;
                // Two columns can have lines at one height.
                let mut near: Option<(f64, usize, usize)> = None;
                for (fragment, f) in page.fragments.iter().enumerate() {
                    let location = crate::vdt::Location { page: page.index, fragment };
                    let Some(i) = book.locate(f, location).filter(|&i| book.items[i].read.block.verse) else {
                        continue;
                    };
                    for line in f.lines.iter() {
                        let r = f.transform.bounds(line.bounds);
                        let own = r.y + line.exchange_baseline(book.view.fonts());
                        let gap = (r.x - mark.bounds.right()).max(mark.bounds.x - r.right()).max(0.);
                        if (own - baseline).abs() < 1. && near.is_none_or(|n| gap < n.0) {
                            near = Some((gap, i, line.line.plain.start));
                        }
                    }
                }
                if let Some((_, i, at)) = near {
                    out.insert((i, at), mark.line.text.clone());
                }
            }
        }
        Self(out)
    }

    pub fn css(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        if !book.items.iter().any(|i| i.read.block.verse) {
            return Ok(());
        }
        out.push_str(".pt-verse-line{display:block;position:relative}\n");
        out.push_str(
            ".pt-bayt{display:flex;flex-wrap:wrap;justify-content:space-between;column-gap:2em;break-inside:avoid}\n",
        );
        out.push_str(".pt-ajuz{margin-inline-start:auto}\n");
        if !self.0.is_empty() {
            let styles = book.view.styles();
            let set = &styles.settings["lineNumbers"];
            let em = styles.body.text.size;
            let size = crate::style::dim(&set["fontSize"], styles.page.dpi, em, 0.8 * em);
            out.push_str(
                ".pt-line-number{position:absolute;inset-inline-end:100%;margin-inline-end:.8em;text-indent:0;",
            );
            writeln!(out, "font-size:{}em;white-space:nowrap;user-select:none}}", ratio(size / em))?;
            out.push_str(".chapter p.pt-numbered{padding-inline-start:3em}\n");
        }
        Ok(())
    }

    /// Whether any line of an item has a number.
    pub fn any(&self, i: usize) -> bool {
        self.0.range((i, 0)..(i + 1, 0)).next().is_some()
    }
}

/// The written lines of a text, in UTF-16 units.
fn lines(value: &str) -> Vec<Range<usize>> {
    let (mut out, mut from, mut at) = (vec![], 0, 0);
    for c in value.chars() {
        if matches!(c, '\n' | '\u{2028}') {
            out.push(from..at);
            from = at + 1;
        }
        at += c.len_utf16();
    }
    out.push(from..at);
    out
}

impl Reader<'_> {
    /// The lines of a poem. False when it is set as any other text.
    pub(super) fn verse(&self, out: &mut String, i: usize, t: &Text) -> Result<bool> {
        let read = &self.book.items[i].read;
        let own = read.text.is_some_and(|text| std::ptr::eq(text, t));
        if self.fixed || !own || !read.block.verse || read.first.role != Role::Paragraph || read.initial().is_some() {
            return Ok(false);
        }
        let styles = self.book.view.styles();
        let style = self.book.view.paragraph_style(read.id).unwrap_or(&styles.body);
        let Some(poem) = Verse::resolve(styles, read.block, style) else { return Ok(false) };
        let rows = verse_rows(read.block);
        let mut breaks = &self.book.items[i].breaks[..];
        let all = lines(&t.value);
        for (n, range) in all.iter().enumerate() {
            let next = all.get(n + 1).map_or(usize::MAX, |r| r.start);
            match &poem.settings {
                VerseSettings::Lines(set) => {
                    let indent = rows.get(n).map_or(0., |r| r.indent) * set.indent_step;
                    let em = |px: f64| N(px / style.text.size);
                    write!(
                        out,
                        r#"<span class="pt-verse-line" style="padding-inline-start:{}em;text-indent:{}em">"#,
                        em(indent + set.hang),
                        em(-set.hang)
                    )?;
                    if let Some(number) = self.assets.verse.0.get(&(i, range.start)) {
                        write!(out, r#"<span class="pt-line-number" aria-hidden="true">{}</span>"#, Xml(number))?;
                    }
                    self.part_of(out, i, t, range.clone(), &mut breaks, next)?;
                }
                VerseSettings::Bayts(set) => {
                    out.push_str(r#"<span class="pt-verse-line pt-bayt"><span class="pt-sadr">"#);
                    let line = t.part(range.clone());
                    let half = line.value.split_once('\t').map(|(half, _)| range.start + half.utf16_len());
                    let end = half.unwrap_or(range.end);
                    let second = if half.is_some() { end + 1 } else { next };
                    self.part_of(out, i, t, range.start..end, &mut breaks, second)?;
                    if half.is_some() {
                        out.push_str("</span>");
                        if let Some(ornament) = &set.ornament {
                            write!(out, r#" <span aria-hidden="true">{}</span>"#, Xml(ornament))?;
                        }
                        out.push_str(r#" <span class="pt-ajuz">"#);
                        self.part_of(out, i, t, second..range.end, &mut breaks, next)?;
                    }
                    out.push_str("</span>");
                }
            }
            out.push_str("</span>\n");
        }
        Ok(true)
    }
}
