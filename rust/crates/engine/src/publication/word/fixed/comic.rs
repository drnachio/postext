//! A comic in drawing objects, with the words of each balloon in a text
//! box of its own.
use super::{
    super::styles::{fonts, size},
    *,
};
use crate::publication::{
    comic::{Lettering, Part, parts},
    xml::Xml,
};
use crate::vdt::Comic;

impl PageWriter<'_, '_> {
    pub(super) fn comic(&mut self, board: &Comic, axes: Transform) -> Result<()> {
        for part in parts(self.view, board)? {
            match part {
                Part::Shape(shape) => {
                    let shape = shape.transformed(axes);
                    self.foreground.extend(shape.bounds());
                    self.layered(&shape)?
                }
                Part::Frame(frame, by) => {
                    for s in frame.surfaces.iter() {
                        self.panel(s.bounds, &s.paint, by.then(axes))?;
                    }
                }
                Part::Picture(image) => self.placed_image(&image, false, axes)?,
                Part::Text(text) => self.lettering(text, axes)?,
            }
        }
        Ok(())
    }

    fn lettering(&mut self, t: Lettering<'_>, axes: Transform) -> Result<()> {
        let dpi = self.dpi;
        let vertical = t.block.vertical.is_some();
        let pitch = twips(t.balloon().text.pitch, dpi).clamp(20, 31680);
        let step = pitch as f64 * dpi / 1440.;
        let count = t.lines().count() as f64;
        let Some(first) = t.lines().next() else { return Ok(()) };
        let b = t.bounds();
        // Another font may be a little wider. The lines keep their centre.
        let slack = dpi / 12.;
        let rect = if vertical {
            let right = b.right() - t.baseline(first) + 0.8 * step;
            Rect::new(right - step * count, b.y - slack, step * count, b.height + 2. * slack)
        } else {
            let top = b.y + t.baseline(first) - 0.8 * step;
            Rect::new(b.x - slack, top, b.width + 2. * slack, step * count + dpi / 72.)
        };
        let color = t.color()?;
        let mut xml = super::text::paragraph("Label", pitch, t.block.rtl, "center", [0; 3], 0, "")?;
        for (i, line) in t.lines().enumerate() {
            if i > 0 {
                xml.push_str("<w:r><w:br/></w:r>");
            }
            for r in &line.runs {
                let face = &r.face;
                let font = self.view.fonts().get(face.id);
                let family = font.map_or(&*t.block.family, |font| &font.descriptor().family);
                let selected = self.writer.fonts.select(family, face.weight, face.italic);
                let mut props = fonts(selected.name);
                if selected.bold {
                    props.push_str("<w:b/><w:bCs/>");
                }
                if selected.italic {
                    props.push_str("<w:i/><w:iCs/>");
                }
                write!(props, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, color.r, color.g, color.b)?;
                let spacing = twips(t.block.tracking, dpi);
                if spacing != 0 {
                    write!(props, r#"<w:spacing w:val="{}"/>"#, spacing.clamp(-31680, 31680))?;
                }
                props.push_str(&size(super::fit::size(face.size, dpi).0));
                if r.level % 2 == 1 {
                    props.push_str("<w:rtl/>");
                }
                let text = Xml(&line.text[r.bytes.clone()]);
                write!(xml, r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)?;
            }
        }
        xml.push_str("</w:p>");
        let (rect, turn) = sheet_rect(rect, t.turn().then(axes));
        self.shape(rect, turn, Shape::Text { role: "label", xml: &xml, vertical })
    }
}
