//! The words that the design of a page prints, apart from its text: running
//! heads and feet, folios, and the labels of a composed page. A reader can
//! select, search and hear them, as in 1.x.
use super::{N, Reader, Xml, fixed::Seen, opening::Piece};
use crate::{
    Page, Result,
    vdt::{Decoration, DecorationSource, RunningElement},
};
use std::fmt::Write;

impl Reader<'_> {
    /// Writes the elements of the template of the page, which are read before
    /// its text, or the ones of its head and its foot, after it.
    pub(super) fn running_copy(
        &self,
        out: &mut String,
        page: &Page,
        seen: &mut Seen<'_>,
        template: bool,
    ) -> Result<()> {
        // The texts of a section opener are the content of the page.
        let own = |el: &&RunningElement| {
            el.content.is_none() && matches!(el.source, DecorationSource::Template { .. }) == template
        };
        for el in page.running.iter().filter(own) {
            let href = self.book.running_action(el).and_then(|d| self.resolve(d));
            let inks = &page.decorations[el.decorations.clone()];
            let lines = || {
                inks.iter().filter_map(|d| match d {
                    Decoration::Text(line) if !line.text().trim().is_empty() => Some(line),
                    _ => None,
                })
            };
            if let Some(href) = &href {
                // The link lies over the whole element, and holds its words.
                let label = Xml(&self.book.running_label(page, el)).to_string();
                let x = |n: f64| N(100. * n / page.bounds.width);
                let y = |n: f64| N(100. * n / page.bounds.height);
                let r = el.bounds;
                write!(
                    out,
                    r#"<a href="{}" aria-label="{label}"><span aria-hidden="true" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"></span>"#,
                    Xml(href),
                    x(r.x),
                    y(r.y),
                    x(r.width),
                    y(r.height)
                )?;
            }
            if lines().next().is_some() {
                out.push_str("<span class=\"pt-running\">");
                for line in lines() {
                    let piece = Piece { linked: href.is_some(), ..line.into() };
                    self.line_copy(out, usize::MAX, page, piece, seen)?;
                }
                out.push_str("</span>");
            }
            // A picture of a template that says something has its name. The
            // ones of running heads are repeated on every page.
            for d in inks.iter().filter(|_| template) {
                if let Decoration::Image(img) = d
                    && !img.decorative
                    && !self.book.alternative(img).trim().is_empty()
                {
                    write!(out, r#"<span role="img" aria-label="{}"></span>"#, Xml(self.book.alternative(img)))?;
                }
            }
            if href.is_some() {
                out.push_str("</a>");
            }
            out.push('\n');
        }
        // The back of a part page can say its title again.
        if let Some((_, lines)) = page.part_back.as_deref().filter(|_| !template) {
            out.push_str("<span class=\"pt-running\">");
            for line in lines.iter().filter(|l| !l.text().trim().is_empty()) {
                self.line_copy(out, usize::MAX, page, line.into(), seen)?;
            }
            out.push_str("</span>\n");
        }
        Ok(())
    }
}
