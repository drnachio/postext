//! Fixed and reflowing editions use one authored sequence. Fixed pages
//! retain line geometry above the hidden SVG, while flow text is unbroken.
use super::{Reader, Xml, assets::Picture, fixed::Seen, inline::leave_link, nest::link_runs, opening::Piece};
use crate::{
    BlockKind, Error, Page, Result,
    publication::book::words,
    vdt::{Decoration, Role, SectionContent},
};
use std::{collections::BTreeMap, fmt::Write};

/// A part that has no page of its own.
pub(super) struct OpenPart {
    pub key: String,
    pub number: String,
    pub title: String,
}
impl OpenPart {
    pub fn label(&self) -> String {
        words(&format!("{} {}", self.number, self.title))
    }
}

impl Reader<'_> {
    /// The parts of a chapter that open with the text after them, by the
    /// item that they precede. The pages of a book tell them in their
    /// running heads only, so the flowing text needs a title.
    pub(super) fn part_titles(&self, chapter: usize) -> BTreeMap<usize, Vec<OpenPart>> {
        let mut out = BTreeMap::<_, Vec<_>>::new();
        let view = self.book.view;
        let Some(text) = view.chapter(chapter).filter(|_| self.epub && !self.fixed) else { return out };
        let mut open = vec![];
        // A later part precedes a later item.
        let mut rest = self.book.chapters[chapter].clone();
        for (index, block) in text.blocks().enumerate() {
            match &block.kind {
                BlockKind::Begin(name) if &**name == "part" => open.push((index, block)),
                BlockKind::End(name) if &**name == "part" => {
                    let Some((start, part)) = open.pop() else { continue };
                    if !open.is_empty() || !crate::layout::part_hidden(view.styles(), part) {
                        continue;
                    }
                    let after = |&i: &usize| {
                        let read = &self.book.items[i].read;
                        read.id.index > index && !matches!(read.first.role, Role::Note(_)) && self.included(i)
                    };
                    let Some(item) = rest.clone().find(after) else { break };
                    rest.start = item;
                    let attr = |key: &str| part.attrs.get(key).map(|v| v.trim().to_owned()).unwrap_or_default();
                    let key = format!("part-{}-{}", chapter + 1, start + 1);
                    let part = OpenPart { key, number: attr("number"), title: attr("title") };
                    // Nothing to say, and nothing to list.
                    if !part.label().is_empty() {
                        out.entry(item).or_default().push(part);
                    }
                }
                _ => (),
            }
        }
        out
    }
    /// Where a row of the contents finds the title of such a part.
    pub(super) fn part_link(&self, i: usize) -> Option<String> {
        let row = self.book.items[i].read.first.contents_entry();
        // A part of the longer book has no place in this one.
        let target = row.filter(|e| e.level == 0 && e.book.is_none())?.target;
        let key = format!("part-{}-{}", target.chapter + 1, target.index + 1);
        let all = || {
            let parts = (0..self.book.chapters.len()).flat_map(|c| self.part_titles(c).into_values().flatten());
            parts.map(|part| part.key).collect()
        };
        self.assets.parts.get_or_init(all).contains(&key).then(|| self.href(target.chapter, &key))
    }
    pub(super) fn part_title(&self, out: &mut String, part: &OpenPart) -> Result<()> {
        write!(out, "<h1 id=\"{}\" class=\"pt-part-title\">", part.key)?;
        if !part.number.is_empty() {
            write!(out, "<span class=\"pt-part-number\">{}</span> ", Xml(&part.number))?;
        }
        writeln!(out, "{}</h1>", Xml(&words(&part.title)))?;
        Ok(())
    }
    pub(super) fn section(
        &self,
        out: &mut String,
        i: usize,
        page: &Page,
        mut seen: Option<&mut Seen<'_>>,
    ) -> Result<()> {
        let item = &self.book.items[i];
        if !self.fixed {
            out.push_str("<div>");
            for &(_, page) in &item.breaks {
                self.page_mark(out, page)?;
            }
        }
        for (element, content) in page.section_content() {
            self.book.validate_size(out.len(), self.options)?;
            if let (SectionContent::Figure(_), Some(Decoration::Image(image))) =
                (content, page.decorations.get(element.decorations.start))
                && self.book.alternative(image).trim().is_empty()
            {
                continue;
            }
            let (tag, text) = match content {
                SectionContent::Heading(level, text) => {
                    let tag = self.assets.outline.tag(i, *level, &text.value);
                    (tag, Some(text))
                }
                SectionContent::Paragraph(text) => ("p", Some(text)),
                SectionContent::Figure(_) => ("figure", None),
            };
            write!(out, "<{tag}")?;
            if !self.fixed && matches!(content, SectionContent::Heading(..)) {
                self.attributes(out, i)?;
            } else {
                if matches!(content, SectionContent::Heading(..)) {
                    self.web_block(out, item.read.location)?;
                    write!(out, " id=\"{}\"", Xml(&item.key))?;
                }
                if let Some(lang) = &item.read.block.language {
                    write!(out, " lang=\"{}\" xml:lang=\"{}\"", Xml(lang), Xml(lang))?;
                }
                if let Some(dir) = item.read.block.direction.as_deref().filter(|s| matches!(*s, "rtl" | "ltr" | "auto"))
                {
                    write!(out, " dir=\"{dir}\"")?;
                }
            }
            out.push('>');
            if let Some(text) = text {
                if let Some(seen) = &mut seen {
                    for decoration in &page.decorations[element.decorations.clone()] {
                        let Decoration::Text(line) = decoration else { return Err(Error::InvalidPosition) };
                        let piece = Piece { design: Some(text), ..line.into() };
                        self.line_copy(out, i, page, piece, seen)?;
                    }
                } else {
                    let (mut open, mut link) = (None, 0..0);
                    let mut next = 0;
                    for (n, (span, value)) in text.runs().enumerate() {
                        let inside = link.contains(&n);
                        if !inside {
                            link = link_runs(text, n, &text.value[next..]).unwrap_or(n..n);
                        }
                        next += value.len();
                        let own = !inside && self.enter_link(out, &mut open, (i, n), span, false)?;
                        super::inline::marked(out, span, value, true, self.place(i), false)?;
                        if own {
                            out.push_str("</a>");
                        }
                    }
                    leave_link(out, &mut open);
                }
            } else {
                let key = element.decorations.start;
                let Decoration::Image(image) = &page.decorations[key] else { return Err(Error::InvalidPosition) };
                let alt = self.book.alternative(image);
                if self.fixed {
                    write!(out, "<span role=\"img\" aria-label=\"{}\"></span>", Xml(alt))?;
                } else {
                    self.picture(out, Picture::Section(i, key), alt, false, image.crop.map(|r| (r, image.bounds)))?;
                }
            }
            writeln!(out, "</{tag}>")?;
        }
        if !self.fixed {
            out.push_str("</div>\n");
        }
        Ok(())
    }
}
