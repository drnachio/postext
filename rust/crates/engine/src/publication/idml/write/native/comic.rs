//! A comic in frames: art, outlines, and the words of each balloon in a
//! text frame of their own.
use super::*;
use crate::publication::comic::{Lettering, Part, parts};
use crate::vdt::Comic;

impl Projection<'_> {
    pub(super) fn comic(&mut self, items: &mut Vec<Item>, f: &Fragment, board: &Comic) -> Result<()> {
        for part in parts(self.view, board)? {
            self.cancel.check()?;
            items.push(match part {
                Part::Frame(frame, by) => {
                    for s in frame.surfaces.iter() {
                        super::heading::panel(items, s.bounds, &s.paint, None, by.then(f.transform));
                    }
                    continue;
                }
                Part::Shape(shape) => super::heading::drawn(&shape.transformed(f.transform), None),
                Part::Picture(image) => Item::Image(self.image(&image, f.transform)?),
                Part::Text(text) => Item::Text(self.lettering(text, f.transform)?),
            });
        }
        Ok(())
    }

    fn lettering(&self, t: Lettering<'_>, axes: Transform) -> Result<Text> {
        let local = t.bounds();
        let (mut bbox, mut rotate) = sheet_rect(local, t.turn().then(axes));
        let vertical = t.block.vertical.is_some();
        if vertical {
            // The frame lies on the axis of its columns, and is then turned.
            let p = bbox.center();
            bbox = Rect::new(p.x - bbox.height / 2., p.y - bbox.width / 2., bbox.height, bbox.width);
            rotate += 90.;
        }
        let color: Arc<str> = ink(t.color()?).into();
        let mut lines = vec![];
        for line in t.lines() {
            let x = bbox.x + line.offset;
            let mut runs = Vec::with_capacity(line.runs.len());
            for r in &line.runs {
                let face = &r.face;
                let font = self.view.fonts().get(face.id);
                let family = font.map_or(&*t.block.family, |font| &font.descriptor().family);
                let style = if face.italic { "italic " } else { "" };
                runs.push(Run {
                    text: line.text[r.bytes.clone()].to_owned(),
                    x: x + r.offset,
                    width: r.width,
                    font_string: format!("{style}{} {}px {family}", face.weight, face.size).into(),
                    color: color.clone(),
                    bold: face.weight >= 700,
                    italic: face.italic,
                    rtl: r.level % 2 == 1,
                    tracking: t.block.tracking,
                    baseline_shift: r.shift,
                    ..Default::default()
                });
            }
            lines.push(Line {
                text: line.text.to_string(),
                // Every line has the measure of the frame. The words stay in
                // one paragraph, centred in it.
                x: bbox.x,
                width: bbox.width,
                baseline: bbox.y + t.baseline(line),
                line_height: t.balloon().text.pitch,
                align: "center".into(),
                runs,
                rtl: t.block.rtl,
                vertical,
                ..Default::default()
            });
        }
        if let Some(line) = lines.last_mut() {
            line.last = true;
        }
        let halo = t.halo()?.map(|(color, width)| super::super::input::Halo { color: ink(color), width_px: width });
        Ok(Text { bbox, rotate, role: "lettering".into(), lines, halo, ..Default::default() })
    }
}
