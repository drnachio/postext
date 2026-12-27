//! Fixed readers paint one hidden layer. Keep a single interactive owner
//! over each linked element and preserve the original selectable lines.
use super::{N, Reader, Xml, fixed::Seen, opening::Piece};
use crate::{
    Page, Result,
    vdt::{HeadingBand, HeadingContent},
};
use std::fmt::Write;

impl Reader<'_> {
    pub(super) fn fixed_heading(
        &self,
        out: &mut String,
        i: usize,
        page: &Page,
        band: &HeadingBand,
        seen: &mut Seen<'_>,
    ) -> Result<()> {
        let f = self.book.items[i].read.first;
        for el in &*band.elements {
            let url = self.book.heading_action(el).and_then(|d| self.resolve(d));
            let bounds = f.transform.bounds(el.bounds);
            let image = match &el.content {
                HeadingContent::Image(img) if !img.decorative => Some(self.book.alternative(img)),
                _ => None,
            };
            if let Some(href) = url.as_deref() {
                let label = self.book.heading_label(i, el);
                write!(out, r#"<a href="{}" aria-label="{}">"#, Xml(href), Xml(&label))?;
            }
            if url.is_some() || image.is_some() {
                // Place the hit box behind the text. A positioned parent
                // would change the coordinate system of its line children.
                let x = |n: f64| N(100. * n / page.bounds.width);
                let y = |n: f64| N(100. * n / page.bounds.height);
                write!(
                    out,
                    r#"<span style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%""#,
                    x(bounds.x),
                    y(bounds.y),
                    x(bounds.width),
                    y(bounds.height)
                )?;
                if let Some(alt) = image {
                    write!(out, r#" role="img" aria-label="{}""#, Xml(alt))?;
                } else {
                    out.push_str(r#" aria-hidden="true""#);
                }
                out.push_str("></span>");
            }
            if let HeadingContent::Text { lines, .. } = &el.content {
                for line in &f.lines[lines.clone()] {
                    let piece = Piece { linked: url.is_some(), ..line.into() };
                    self.line_copy(out, i, page, piece, seen)?;
                }
            }
            if url.is_some() {
                out.push_str("</a>");
            }
        }
        Ok(())
    }
}

impl Reader<'_> {
    pub(super) fn heading_details(&self, out: &mut String, i: usize, title: &str, band: &HeadingBand) -> Result<()> {
        use super::assets::Picture;
        let mut first = true;
        for field in self.book.heading_fields(i, title, band) {
            let strip = !first;
            let text = if first { &field.text } else { field.text.trim_start_matches(['·', '•', '|']).trim_start() };
            if text.is_empty() {
                continue;
            }
            if first {
                out.push_str(r#"<p class="heading-meta">"#);
                first = false;
            } else {
                out.push_str(" · ");
            }
            if let Some(rows) = field.styled {
                let mut leading = true;
                for (n, line) in rows.iter().enumerate() {
                    if n > 0 && !leading {
                        out.push(' ');
                    }
                    let mut runs: Vec<_> = line.line.runs.iter().filter(|r| !r.is_leader()).collect();
                    runs.sort_by_key(|r| r.text.start);
                    for run in runs {
                        let mut value = &line.line.text[run.text.clone()];
                        // The separator and whitespace can span runs or
                        // lines. Consume Unicode characters in each run,
                        // irrespective of the visual order of the glyphs.
                        if leading {
                            value = value.trim_start();
                            if strip {
                                value = value.trim_start_matches(['·', '•', '|']).trim_start();
                            }
                            if value.is_empty() {
                                continue;
                            }
                            leading = false;
                        }
                        if let Some(eq) = &run.equation {
                            self.formula(out, eq, run.size)?;
                            continue;
                        }
                        // A superscript and subscript have the same size.
                        // Their positions are on opposite sides of the baseline.
                        let script =
                            run.script_size.then(|| line.line.glyphs.get(run.glyphs.start)).flatten().map(|glyph| {
                                let up = if line.line.writing.vertical() {
                                    glyph.origin.x > line.line.baseline
                                } else {
                                    glyph.origin.y < line.line.baseline
                                };
                                if up { "sup" } else { "sub" }
                            });
                        let marks = [run.italic.then_some("em"), (run.weight >= 600).then_some("strong"), script];
                        for mark in marks.into_iter().flatten() {
                            write!(out, "<{mark}>")?;
                        }
                        if run.combined {
                            out.push_str(r#"<span style="text-combine-upright:all">"#);
                        }
                        write!(out, "{}", Xml(value))?;
                        if run.combined {
                            out.push_str("</span>");
                        }
                        for mark in marks.into_iter().rev().flatten() {
                            write!(out, "</{mark}>")?;
                        }
                    }
                }
            } else if field.italic {
                write!(out, "<em>{}</em>", Xml(text))?;
            } else {
                write!(out, "{}", Xml(text))?;
            }
        }
        if !first {
            out.push_str("</p>\n");
        }
        for (index, el) in band.elements.iter().enumerate() {
            let HeadingContent::Image(img) = &el.content else { continue };
            let slot = Picture::Heading(i, index);
            if self.assets.images.contains_key(&slot) {
                out.push_str("<figure>");
                self.picture(out, slot, self.book.alternative(img), false, None)?;
                out.push_str("</figure>\n");
            }
        }
        Ok(())
    }
}
