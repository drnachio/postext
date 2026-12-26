//! Shadings of the gradients in a design, and the masks they need. The
//! page resources hold them all, by the order in which they are first used.
use super::{
    ColorSpace,
    file::{File, Num, Ref, refs},
    inks::Inks,
};
use crate::{
    Result,
    paint::{Blend, Gradient, GradientLine},
};
use std::{collections::BTreeMap, fmt::Write};

/// The name of a mode in a graphics state.
pub(super) fn mode(blend: Blend) -> Option<&'static str> {
    Some(match blend {
        Blend::Normal => "Normal",
        Blend::Multiply => "Multiply",
        Blend::Screen => "Screen",
        Blend::Overlay => "Overlay",
        Blend::Darken => "Darken",
        Blend::Lighten => "Lighten",
        Blend::ColorDodge => "ColorDodge",
        Blend::ColorBurn => "ColorBurn",
        Blend::HardLight => "HardLight",
        Blend::SoftLight => "SoftLight",
        Blend::Difference => "Difference",
        Blend::Exclusion => "Exclusion",
        Blend::Hue => "Hue",
        Blend::Saturation => "Saturation",
        Blend::Color => "Color",
        Blend::Luminosity => "Luminosity",
        Blend::DestinationIn => return None,
    })
}

/// A piecewise function of the place along the gradient. Two stops at the
/// same place are an edge.
pub(super) fn function(file: &mut File, stops: &[(f64, String)]) -> Result<Ref> {
    let mut points: Vec<(f64, &str)> = Vec::with_capacity(stops.len() + 2);
    if let Some((at, value)) = stops.first().filter(|s| s.0 > 0.) {
        points.extend((*at > 0.).then_some((0., &**value)));
    }
    points.extend(stops.iter().map(|(at, value)| (*at, &**value)));
    if let Some((_, value)) = stops.last().filter(|s| s.0 < 1.) {
        points.push((1., value));
    }
    let mut ids = Vec::with_capacity(points.len());
    let mut boundaries = String::new();
    for p in points.windows(2).filter(|p| p[1].0 > p[0].0) {
        if !ids.is_empty() {
            write!(boundaries, " {}", Num(p[0].0))?
        }
        ids.push(file.add(&format!("<< /FunctionType 2 /Domain [0 1] /C0 [{}] /C1 [{}] /N 1 >>", p[0].1, p[1].1))?);
    }
    if ids.len() == 1 {
        return Ok(ids[0]);
    }
    file.add(&format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions {} /Bounds [{boundaries} ] /Encode [{}] >>",
        refs(&ids),
        "0 1 ".repeat(ids.len())
    ))
}

/// Resources that a page asks for while it is painted.
#[derive(Default)]
pub(super) struct Shadings {
    paints: BTreeMap<String, usize>,
    refs: Vec<Ref>,
    states: BTreeMap<String, usize>,
}

fn geometry(line: GradientLine, scale: f64) -> String {
    match line {
        GradientLine::Linear(a, b) => {
            let [a, b, c, d] = [a.x, a.y, b.x, b.y].map(|n| Num(n * scale));
            format!("/ShadingType 2 /Coords [{a} {b} {c} {d}]")
        }
        GradientLine::Radial { center, focal, radius } => {
            let [a, b, c, d, r] = [focal.x, focal.y, center.x, center.y, radius.max(0.01)].map(|n| Num(n * scale));
            format!("/ShadingType 3 /Coords [{a} {b} 0 {c} {d} {r}]")
        }
    }
}

impl Shadings {
    /// Select a graphics state with these entries.
    pub fn state(&mut self, out: &mut String, entries: String) -> Result<()> {
        let n = self.states.len();
        let id = self.states.entry(entries).or_insert(n);
        writeln!(out, "/E{id} gs")?;
        Ok(())
    }

    fn shading(&mut self, file: &mut File, g: &Gradient, scale: f64, inks: Option<&mut Inks<'_>>) -> Result<Ref> {
        let (space, amounts) = match inks {
            Some(inks) => inks.ramp(file, &g.stops.iter().map(|s| s.color).collect::<Vec<_>>())?,
            None => {
                let alpha = g.stops.iter().map(|s| Num(f64::from(s.color.a) / 255.).to_string());
                (format!("/{}", ColorSpace::Grayscale.device()), alpha.collect())
            }
        };
        let stops = g.stops.iter().map(|s| s.offset).zip(amounts).collect::<Vec<_>>();
        let f = function(file, &stops)?;
        file.add(&format!("<< {} /ColorSpace {space} /Function {f} /Extend [true true] >>", geometry(g.line, scale),))
    }

    /// Paint the current clip with a gradient.
    pub fn fill(
        &mut self,
        file: &mut File,
        inks: &mut Inks<'_>,
        out: &mut String,
        g: &Gradient,
        scale: f64,
    ) -> Result<()> {
        inks.knock();
        let mut g = g.clone();
        if g.stops.iter().any(|s| s.color.a != 255) {
            let mut stops = g.stops.to_vec();
            for s in &mut stops {
                s.color = inks.flatten(s.color)?;
            }
            g.stops = stops.into();
        }
        match g.alpha() {
            Some(255) => (),
            Some(a) => {
                let a = Num(f64::from(a) / 255. * inks.opacity);
                self.state(out, format!("/ca {a} /CA {a}"))?
            }
            None => self.mask(file, out, &g, scale)?,
        }
        let key = format!("{g:?}");
        let id = match self.paints.get(&key) {
            Some(&id) => id,
            None => {
                let made = self.shading(file, &g, scale, Some(inks))?;
                self.refs.push(made);
                self.paints.insert(key, self.refs.len() - 1);
                self.refs.len() - 1
            }
        };
        writeln!(out, "/H{id} sh")?;
        Ok(())
    }

    /// Let what follows be as opaque as the gradient is in each place. The
    /// mask takes the coordinates in use when it is selected.
    pub fn mask(&mut self, file: &mut File, out: &mut String, g: &Gradient, scale: f64) -> Result<()> {
        let shading = self.shading(file, g, scale, None)?;
        let form = file.stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [-32000 -32000 32000 32000] /Resources << /Shading << /H0 {shading} >> >> /Group << /S /Transparency /CS /DeviceGray >>"
            ),
            b"/H0 sh\n",
            true,
        )?;
        self.state(out, format!("/SMask << /S /Luminosity /G {form} >>"))
    }

    pub fn write_states(&self, file: &mut File, out: &mut String) -> Result<()> {
        for (entries, id) in &self.states {
            write!(out, " /E{id} {}", file.add(&format!("<< /Type /ExtGState {entries} >>"))?)?;
        }
        Ok(())
    }
    /// The entry of the page resources, if any gradient was drawn.
    pub fn resources(&self) -> Result<String> {
        let mut out = String::new();
        if !self.refs.is_empty() {
            out.push_str(" /Shading <<");
            for (i, id) in self.refs.iter().enumerate() {
                write!(out, " /H{i} {id}")?;
            }
            out.push_str(" >>");
        }
        Ok(out)
    }
}
