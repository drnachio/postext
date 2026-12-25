//! DrawingML equations in the page facsimile. The adjacent no-proof
//! run reserves space. Only the manuscript writer creates editable OMML.
use super::{
    super::media::{Picture, PictureFrame},
    PageWriter, Result, sheet_rect,
};
use crate::{Equation, EquationInk, Error, GlyphCache, PlacedLine, Rect, Transform, publication::svg, vdt::Image};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Default)]
pub(super) struct Pictures {
    // All equation Arcs stay alive in this page's immutable snapshot.
    // Identity is used for lookup only, never for output ordering.
    by_run: BTreeMap<(*const Equation, [u8; 4]), Picture>,
    glyphs: Option<GlyphCache>,
}

impl PageWriter<'_, '_> {
    fn math_picture(&mut self, ink: EquationInk<'_>, bounds: Rect) -> Result<Picture> {
        let c = ink.run.color;
        let key = (std::ptr::from_ref(ink.equation), [c.r, c.g, c.b, c.a]);
        if let Some(picture) = self.equations.by_run.get(&key) {
            return Ok(*picture);
        }
        let cache = self.equations.glyphs.get_or_insert_with(|| GlyphCache::new(self.view.fonts(), 64 * 1024));
        let xml = svg::equation_picture(ink, cache, self.writer.options.max_bytes)?;
        let image = Image {
            id: "math".into(),
            file: None,
            svg: Some(Arc::from(xml)),
            bounds,
            alt: ink.equation.formula.tex().into(),
            decorative: false,
            crop: None,
            video: None,
            diagram: None,
            intrinsic: None,
            slices: None,
            labels: None,
            tint: None,
        };
        let picture = self
            .writer
            .picture(self.view.document(), Some(self.view), &image, self.dpi, Some(self.page.index))?
            .ok_or_else(|| Error::Export("cannot embed equation in Word".into()))?;
        self.equations.by_run.insert(key, picture);
        Ok(picture)
    }

    pub(super) fn equations(&mut self, lines: &[PlacedLine], transform: Transform) -> Result<()> {
        for line in lines {
            for run in line.line.runs.iter() {
                let Some(equation) = run.equation.as_deref() else { continue };
                let layout = &equation.layout;
                if layout.width <= 0. || layout.height() <= 0. {
                    continue;
                }
                let ink = EquationInk { equation, run, transform: Transform::IDENTITY };
                let rect = Rect::new(0., 0., run.advance, layout.height());
                let picture = self.math_picture(ink, rect)?;
                // Use the rounded line box for the drawing extent. A turned
                // frame transforms the centre and the local writing axes.
                let origin = line.origin();
                let place = if line.line.writing.vertical() {
                    Transform([0., 1., -1., 0., line.baseline() + layout.ascent, origin.y + run.start])
                } else {
                    Transform([1., 0., 0., 1., origin.x + run.start, line.baseline() - layout.ascent])
                };
                let (r, turn) = sheet_rect(rect, place.then(transform));
                let size = self.start_anchor("math", r, "", true, None)?;
                picture.graphic(
                    &mut self.writer.body,
                    *self.drawing,
                    "math",
                    Some(""),
                    PictureFrame { size, turn, crop: None },
                )?;
                self.end_anchor();
            }
        }
        Ok(())
    }
}
