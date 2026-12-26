//! Axial and radial shadings with piecewise interpolation. The gradient
//! axes and the opacity mask share the same user-space transformation.
use super::super::{ColorSpace, shading::function};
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
        let stops = ramp.gradient.stops();
        let (space, amounts) = if alpha {
            let values = stops.iter().map(|s| Num(s.opacity().get().into()).to_string());
            (format!("/{}", ColorSpace::Grayscale.device()), values.collect())
        } else {
            self.inks.knock();
            self.inks.ramp(&mut self.file, &stops.iter().map(|s| rgb(s.color())).collect::<Vec<_>>())?
        };
        let points: Vec<_> = stops.iter().map(|s| f64::from(s.offset().get())).zip(amounts).collect();
        let f = function(&mut self.file, &points)?;
        self.file.add(&format!("<< {} /ColorSpace {space} /Function {f} /Extend [true true] >>", ramp.geometry,))
    }
}
