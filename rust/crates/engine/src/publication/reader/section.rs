//! Fixed and reflowing editions use one authored sequence. Fixed pages
//! retain line geometry above the hidden SVG, while flow text is unbroken.
use super::{Reader, Xml, assets::Picture, fixed::Seen, inline::leave_link, nest::link_runs, opening::Piece};
use crate::{
    Error, Page, Result,
    vdt::{Decoration, SectionContent},
};
use std::fmt::Write;

impl Reader<'_> {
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
            let (tag, text) = match content {
                SectionContent::Heading(level, text) => {
                    let tag = self.assets.outline.tag(i, *level);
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
