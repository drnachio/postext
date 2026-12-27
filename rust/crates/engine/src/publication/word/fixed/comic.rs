//! A comic in drawing objects, with the words of each balloon in a text
//! box of its own.
use super::{
    super::{
        map,
        styles::{fonts, size},
    },
    *,
};
use crate::publication::{
    comic::{Lettering, Part, parts},
    xml::Xml,
};
use crate::vdt::Comic;

impl PageWriter<'_, '_> {
    pub(super) fn comic(&mut self, f: &Fragment, board: &Comic) -> Result<()> {
        let axes = f.transform;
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
                Part::Text(text) => self.lettering(f, text)?,
            }
        }
        Ok(())
    }

    fn lettering(&mut self, f: &Fragment, t: Lettering<'_>) -> Result<()> {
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
        let mut xml = super::text::paragraph("Lettering", pitch, t.block.rtl, "center", [0; 3], 0, "")?;
        let mut runs = String::new();
        let mut log = map::Fragment::default();
        for (i, line) in t.lines().enumerate() {
            if i > 0 {
                runs.push_str("<w:r><w:br/></w:r>");
                log.text.push('\n');
                log.unit(None);
            }
            for r in &line.runs {
                let face = &r.face;
                let font = self.view.fonts().get(face.id);
                let family = font.map_or(&*t.block.family, |font| &font.descriptor().family);
                let selected = self.writer.fonts.select(family, face.weight, face.italic);
                // Only the words marked in the script are bold or italic by
                // themselves. The face of the balloon is a style.
                let base = &t.block.face;
                let bold = selected.bold && face.weight > base.weight;
                let italic = selected.italic && !base.italic;
                let weight = if selected.bold && !bold { "W" } else { "" };
                let slant = if selected.italic && !italic { "S" } else { "" };
                let mut props = String::new();
                if !weight.is_empty() || !slant.is_empty() {
                    write!(props, r#"<w:rStyle w:val="PostextFace{weight}{slant}"/>"#)?;
                }
                props.push_str(&fonts(selected.name));
                let mut flags = String::new();
                if bold {
                    props.push_str("<w:b/><w:bCs/>");
                    flags.push('b');
                }
                if italic {
                    props.push_str("<w:i/><w:iCs/>");
                    flags.push('i');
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
                let words = &line.text[r.bytes.clone()];
                write!(runs, r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#, Xml(words))?;
                let at = log.units;
                log.text.push_str(words);
                for _ in words.encode_utf16() {
                    log.unit(None);
                }
                log.run_format(at, &flags, None, italic.then_some(true));
            }
        }
        let axes = f.transform;
        let placed = t.placed;
        let own = std::ptr::eq(t.block, &t.balloon().text.block);
        if own && let Some(printed) = t.balloon().printed.as_ref().filter(|p| p.text == log.text) {
            let mut units = printed.text.encode_utf16().enumerate();
            let at = |(i, c)| if c == 10 { None } else { placed.panel.source_at(placed.index, i) };
            log.project(units.by_ref().map(at).collect());
        }
        let chapter = f.block.chapter + self.chapter_base;
        let block = format!("c{chapter}:cm{}:p{}:b{}", f.block.index, placed.panel.index(), placed.index);
        let (open, close) = self.bookmark(log, block, chapter, "balloon", None)?;
        write!(xml, "{open}{runs}{close}</w:p>")?;
        let (rect, turn) = sheet_rect(rect, t.turn().then(axes));
        self.shape(rect, turn, Shape::Text { role: "balloon", xml: &xml, vertical })
    }
}
