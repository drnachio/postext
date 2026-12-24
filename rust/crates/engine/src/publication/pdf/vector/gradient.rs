//! Axial and radial shadings with piecewise interpolation. The gradient
//! axes and the opacity mask share the same user-space transformation.
use super::super::{ColorSpace, inks::luma, shading::function};
use super::{Form, Num, Output, Ref, path, paths::rgb, transform, usvg};
use crate::{Error, Rect, Result};
use std::fmt::Write;

struct Ramp<'a> {
    gradient: &'a usvg::BaseGradient,
    geometry: String,
}

impl<'a> Ramp<'a> {
    fn new(paint: &'a usvg::Paint) -> Result<Self> {
        match paint {
            usvg::Paint::LinearGradient(g) => {
                let [x, y, a, b] = [g.x1(), g.y1(), g.x2(), g.y2()].map(|s| Num(s.into()));
                Ok(Self { gradient: g, geometry: format!("/ShadingType 2 /Coords [{x} {y} {a} {b}]") })
            }
            usvg::Paint::RadialGradient(g) => {
                let [x, y, r, a, b, d] =
                    [g.fx(), g.fy(), g.fr().get(), g.cx(), g.cy(), g.r().get()].map(|s| Num(s.into()));
                Ok(Self { gradient: g, geometry: format!("/ShadingType 3 /Coords [{x} {y} {r} {a} {b} {d}]") })
            }
            _ => Err(Error::Unsupported("PDF gradient paint".into())),
        }
    }
}

impl Output<'_> {
    pub(super) fn shade(&mut self, form: &mut Form, paint: &usvg::Paint, bounds: Rect, mut keys: String) -> Result<()> {
        let ramp = Ramp::new(paint)?;
        let t = transform(ramp.gradient.transform());
        if ramp.gradient.stops().iter().any(|s| s.opacity().get() != 1.) {
            let mut mask = Form::default();
            let id = self.shading(&ramp, true)?;
            path::transform(&mut mask.data, t)?;
            mask.shade(id)?;
            let alpha = mask.finish(&mut self.file, self.inks.spaces, bounds, Some(ColorSpace::Grayscale))?;
            write!(keys, " /SMask << /S /Luminosity /G {alpha} >>")?;
        }
        let id = self.shading(&ramp, false)?;
        form.state(keys)?;
        path::transform(&mut form.data, t)?;
        form.shade(id)
    }

    fn shading(&mut self, ramp: &Ramp<'_>, alpha: bool) -> Result<Ref> {
        let space = if alpha { ColorSpace::Grayscale } else { self.target.space };
        let stops = ramp.gradient.stops();
        let mut points = Vec::with_capacity(stops.len());
        for (i, s) in stops.iter().enumerate() {
            if i % 256 == 0 {
                self.cancel.check()?
            }
            let c = rgb(s.color());
            let value = if alpha {
                Num(s.opacity().get().into()).to_string()
            } else if let Some(t) = &self.inks.press {
                let [c, m, y, k] = t.from_rgb(c.channels()).map(Num);
                format!("{c} {m} {y} {k}")
            } else if space == ColorSpace::Grayscale {
                Num(luma(c)).to_string()
            } else {
                let [r, g, b] = c.channels().map(Num);
                format!("{r} {g} {b}")
            };
            points.push((s.offset().get().into(), value));
        }
        let f = function(&mut self.file, &points)?;
        self.file.add(&format!(
            "<< {} /ColorSpace /{} /Function {f} /Extend [true true] >>",
            ramp.geometry,
            space.device()
        ))
    }
}
