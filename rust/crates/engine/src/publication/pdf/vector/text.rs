//! Use the font and positions selected by the SVG shaper. An SVG family
//! name may be an alias in the book. Match its actual bytes and face index.
use super::{Form, Num, Output, paths::rgb, transform, usvg};
use crate::{FontId, Result};
use std::{collections::BTreeMap, fmt::Write};
use usvg::fontdb::{Database, ID};

impl Output<'_> {
    pub(super) fn svg_letters(&mut self, form: &mut Form, text: &usvg::Text, db: &Database) -> Result<bool> {
        let mut faces = BTreeMap::<ID, FontId>::new();
        let library = self.book.view.fonts();
        let mut logical = String::new();
        for span in text.layouted().iter().filter(|s| s.visible) {
            if span.stroke.is_some()
                || !matches!(span.fill.as_ref().map(|f| f.paint()), Some(usvg::Paint::Color(_)))
                || span.underline.is_some()
                || span.overline.is_some()
                || span.line_through.is_some()
            {
                return Ok(false);
            }
            for (i, g) in span.positioned_glyphs.iter().enumerate() {
                if i % 256 == 0 {
                    self.cancel.check()?
                }
                if g.id.0 == 0 || g.text.is_empty() {
                    return Ok(false);
                }
                // The shaper asks for a weight axis of every bold text. The
                // faces taken here have no axes, so it changes nothing.
                if let std::collections::btree_map::Entry::Vacant(slot) = faces.entry(g.font) {
                    let found = db
                        .with_face_data(g.font, |bytes, index| {
                            library.iter().find_map(|(id, face)| {
                                let descriptor = face.descriptor();
                                (descriptor.index == index
                                    && descriptor.axes.is_empty()
                                    && std::ptr::eq(bytes, face.bytes().as_ref()))
                                .then_some(id)
                            })
                        })
                        .flatten();
                    let Some(id) = found else { return Ok(false) };
                    slot.insert(id);
                }
                logical.push_str(&g.text);
            }
        }
        // A multi-glyph cluster or reordered run needs a separate mapping.
        // Keep its normalized geometry intact instead of claiming a false
        // text order from the sequence in the drawing.
        if logical.is_empty() || !logical.chars().eq(text.chunks().iter().flat_map(|c| c.text().chars())) {
            return Ok(false);
        }
        let mut units = Vec::new();
        for span in text.layouted().iter().filter(|s| s.visible) {
            let Some(fill) = span.fill.as_ref() else { continue };
            let usvg::Paint::Color(color) = fill.paint() else { continue };
            let color = rgb(*color);
            if self.inks.hides(color) {
                continue;
            }
            form.data.push_str("q\n");
            let mut keys = String::new();
            if fill.opacity().get() != 1. {
                let a = Num(fill.opacity().get().into());
                write!(keys, "/ca {a} /CA {a}")?;
            }
            if self.inks.overprint(color, false)? {
                keys.push_str(" /OP true /op true /OPM 1")
            }
            form.state(keys)?;
            self.inks.paint(&mut form.data, color, false)?;
            form.data.push_str("BT\n");
            let mut active = None;
            for g in &span.positioned_glyphs {
                let id = faces[&g.font];
                let face = library.get(id).ok_or(crate::Error::InvalidPosition)?;
                let font = self.fonts.select(&mut self.file, id, face)?;
                form.fonts.insert(id.index(), font.id);
                let size = f64::from(g.font_size());
                if active != Some((id, size)) {
                    writeln!(form.data, "/F{} {} Tf", id.index(), Num(size))?;
                    active = Some((id, size));
                }
                units.clear();
                units.extend(g.text.encode_utf16());
                let actual = !font.matches_mapping(g.id.0, &units);
                if actual {
                    writeln!(form.data, "/Span << /ActualText {} >> BDC", super::super::file::string(&g.text))?
                }
                let cid = font.cid(g.id.0, &units);
                let [a, b, c, d, x, y] = transform(g.outline_transform()).0;
                let scale = f64::from(face.metrics().units_per_em) / size;
                let [a, b, c, d] = [a, b, c, d].map(|v| Num(v * scale));
                writeln!(form.data, "{a} {b} {c} {d} {} {} Tm <{cid:04X}> Tj", Num(x), Num(y))?;
                if actual {
                    form.data.push_str("EMC\n")
                }
            }
            form.data.push_str("ET\nQ\n");
        }
        Ok(true)
    }
}
