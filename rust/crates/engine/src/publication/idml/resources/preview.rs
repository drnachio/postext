//! Preserve the authoring preview separately from ICC transforms for
//! production. Channels are tinted before clipping to screen gamut.
use super::super::{Code, Error, Limits, Result, design::plain};
use super::{Color, ColorModel, ColorSpace, GradientKind, MixedInk, Paint, Resources, SpecialColor, Swatch};
use crate::{color::Lab, project::decode_url};
use serde::Serialize;

/// Resolved ink or paint role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorKind {
    /// Process components.
    #[default]
    Process,
    /// Named spot ink.
    Spot,
    /// Unprinted paper.
    Paper,
    /// Built-in black.
    Black,
    /// Registration color.
    Registration,
    /// Gradient with resolved stops.
    Gradient,
    /// Ink mixture.
    MixedInk,
}

/// Swatch preview and retained process or spot information.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedColor {
    /// Tinted RGB screen preview.
    pub hex: String,
    /// Untinted process components in percent, when specified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmyk: Option<[f64; 4]>,
    /// Spot name, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<String>,
    /// Contributing spot inks in declared order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mixed_spots: Option<Vec<String>>,
    /// Combined tint as a fraction.
    pub tint: f64,
    /// Paint category.
    pub kind: ColorKind,
    /// All gradient stops.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops: Option<Vec<ResolvedStop>>,
    /// Gradient type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient_type: Option<GradientKind>,
}

/// A gradient stop with its resolved color.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStop {
    /// Stop location in percent.
    pub location: f64,
    /// Interpolation midpoint.
    pub midpoint: f64,
    /// Paint, absent when unresolved.
    #[serde(rename = "colour", skip_serializing_if = "Option::is_none")]
    pub color: Option<ResolvedColor>,
}

/// RGB preview on a 0 to 255 scale from device CMYK percentages.
pub fn cmyk_preview([c, m, y, k]: [f64; 4]) -> [f64; 3] {
    let key = 1. - k.clamp(0., 100.) / 100.;
    [c, m, y].map(|v| 255. * (1. - v.clamp(0., 100.) / 100.) * key)
}
/// Unclipped D50 Lab to RGB preview in the IDML reader's 0 to 255 scale.
pub fn lab_preview([l, a, b]: [f64; 3]) -> [f64; 3] {
    // Match the source preview's white point and two matrix operations,
    // leaving out-of-gamut channels available to the following tint.
    let [u, v, w] = Lab { l, a, b }.to_xyz([0.96422, 1., 0.82521]);
    let x = 0.9555766 * u - 0.0230393 * v + 0.0631636 * w;
    let y = -0.0282895 * u + 1.0099416 * v + 0.0210077 * w;
    let z = 0.0122982 * u - 0.020483 * v + 1.3299098 * w;
    [
        3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.969266 * x + 1.8760108 * y + 0.041556 * z,
        0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    ]
    .map(|v| 255. * if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 })
}
/// Hue in degrees, saturation and brightness in percent, to RGB preview.
pub fn hsb_preview([h, s, v]: [f64; 3]) -> [f64; 3] {
    let sat = s.clamp(0., 100.) / 100.;
    let val = v.clamp(0., 100.) / 100.;
    [5., 3., 1.].map(|n| {
        let k = (n + ((h % 360. + 360.) % 360.) / 60.) % 6.;
        255. * (val - val * sat * k.min(4. - k).clamp(0., 1.))
    })
}
fn rgb(space: ColorSpace, values: &[f64]) -> Option<[f64; 3]> {
    if values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(match space {
        ColorSpace::Cmyk => cmyk_preview(*values.first_chunk()?),
        ColorSpace::Rgb => *values.first_chunk()?,
        ColorSpace::Lab => lab_preview(*values.first_chunk()?),
        ColorSpace::Hsb => hsb_preview(*values.first_chunk()?),
        _ => return None,
    })
}
fn cmyk(space: ColorSpace, v: &[f64]) -> Option<[f64; 4]> {
    if space != ColorSpace::Cmyk {
        return None;
    }
    v.first_chunk().copied()
}
pub(in super::super) fn process(rgb: [f64; 3]) -> [f64; 4] {
    let [r, g, b] = rgb.map(|v| v.clamp(0., 255.) / 255.);
    let k = 1. - r.max(g).max(b);
    if k >= 1. {
        return [0., 0., 0., 100.];
    }
    let convert = |v| (1. - v - k) / (1. - k) * 100.;
    [convert(r), convert(g), convert(b), k * 100.]
}
fn hex(rgb: [f64; 3], tint: f64) -> String {
    let [r, g, b] = rgb.map(|v| (255. - (255. - v) * tint).clamp(0., 255.).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}
impl Color {
    fn preview_components(&self) -> Option<[f64; 4]> {
        cmyk(self.space, &self.value).or_else(|| {
            let alt = self.alternate.as_ref()?;
            if self.model != ColorModel::Spot {
                return None;
            }
            cmyk(alt.space, &alt.value)
        })
    }
    fn preview(&self, name: &str, tint: f64) -> Option<ResolvedColor> {
        let rgb = rgb(self.space, &self.value)?;
        let kind = match self.special {
            Some(SpecialColor::Paper) => ColorKind::Paper,
            Some(SpecialColor::Black) => ColorKind::Black,
            Some(SpecialColor::Registration) => ColorKind::Registration,
            _ if self.model == ColorModel::Registration => ColorKind::Registration,
            _ if self.model == ColorModel::Spot => ColorKind::Spot,
            _ => ColorKind::Process,
        };
        Some(ResolvedColor {
            kind,
            tint,
            hex: hex(rgb, tint),
            cmyk: self.preview_components(),
            spot: (self.model == ColorModel::Spot).then(|| name.into()),
            ..Default::default()
        })
    }
}
impl Resources {
    fn spot(&self, name: &str) -> Option<(&str, &Color)> {
        if let Some(swatch) = self.swatches.get(&format!("Color/{name}"))
            && let Paint::Color(c) = &swatch.paint
        {
            return Some((&swatch.name, c));
        }
        self.swatches.values().find_map(|s| match &s.paint {
            Paint::Color(c) if c.model == ColorModel::Spot && s.name == name => Some((s.name.as_str(), c)),
            _ => None,
        })
    }
    fn mixed(&self, mix: &MixedInk, tint: f64) -> Option<ResolvedColor> {
        let mut out = ResolvedColor { kind: ColorKind::MixedInk, tint, ..Default::default() };
        if let Some(rgb) = rgb(mix.space, &mix.value) {
            out.hex = hex(rgb, tint);
            out.cmyk = cmyk(mix.space, &mix.value);
            return Some(out);
        }
        if mix.inks.is_empty() || mix.inks.len() != mix.values.len() {
            return None;
        }
        let mut spots = Vec::new();
        let mut amounts = [0.; 4];
        for (ink, value) in mix.inks.iter().zip(&mix.values) {
            if !value.is_finite() {
                return None;
            }
            let raw = ink.strip_prefix("Ink/").unwrap_or(ink);
            let name = decode_url(raw, true);
            let name = plain(name.as_deref().unwrap_or(raw));
            let share = value.clamp(0., 100.) / 100.;
            if let Some(index) =
                ["Process Cyan", "Process Magenta", "Process Yellow", "Process Black"].iter().position(|v| *v == name)
            {
                amounts[index] += 100. * share;
            } else {
                let (label, ink) = self.spot(name)?;
                let rgb = rgb(ink.space, &ink.value)?;
                let components = ink.preview_components().unwrap_or_else(|| process(rgb));
                for (v, c) in amounts.iter_mut().zip(components) {
                    *v += c * share
                }
                spots.push(if label.is_empty() { name.into() } else { label.into() })
            }
        }
        let amounts = amounts.map(|v| v.clamp(0., 100.));
        out.hex = hex(cmyk_preview(amounts), tint);
        out.cmyk = Some(amounts);
        out.mixed_spots = Some(spots);
        Some(out)
    }
    fn resolve(&self, s: &Swatch, tint: f64, depth: usize, remaining: &mut usize) -> Result<Option<ResolvedColor>> {
        let result = match &s.paint {
            Paint::None => None,
            Paint::Color(c) => c.preview(&s.name, tint),
            Paint::MixedInk(m) => self.mixed(m, tint),
            Paint::Tint(t) if depth <= 8 => {
                let Some(base) = self.swatches.get(&t.base) else { return Ok(None) };
                return self.resolve(base, tint * (t.tint.clamp(0., 100.) / 100.), depth + 1, remaining);
            }
            Paint::Gradient(g) if depth <= 8 => {
                *remaining = remaining
                    .checked_sub(g.stops.len())
                    .ok_or_else(|| Error::new(Code::TooLarge, "gradient resolution exceeds stop budget"))?;
                let mut stops = Vec::with_capacity(g.stops.len());
                for stop in &g.stops {
                    let color = match self.swatches.get(&stop.color) {
                        Some(base) if !matches!(base.paint, Paint::Gradient(_)) => {
                            self.resolve(base, tint, depth + 1, remaining)?
                        }
                        _ => None,
                    };
                    stops.push(ResolvedStop { location: stop.location, midpoint: stop.midpoint, color })
                }
                let Some(first) = stops.iter().find_map(|s| s.color.as_ref()) else { return Ok(None) };
                Some(ResolvedColor {
                    kind: ColorKind::Gradient,
                    tint,
                    hex: first.hex.clone(),
                    cmyk: first.cmyk,
                    gradient_type: Some(g.kind),
                    stops: Some(stops),
                    ..Default::default()
                })
            }
            _ => None,
        };
        Ok(result)
    }
    /// Resolve a swatch and an optional tint percentage. Absent swatches
    /// and unpainted content return no color. This is a document preview,
    /// separate from production conversions through an ICC output profile.
    pub fn resolve_color(&self, key: &str, tint: Option<f64>) -> Result<Option<ResolvedColor>> {
        self.resolve_color_with(key, tint, Limits::default().max_nodes)
    }
    /// Limit the total number of expanded gradient stops for this lookup.
    pub fn resolve_color_with(&self, key: &str, tint: Option<f64>, max_stops: usize) -> Result<Option<ResolvedColor>> {
        let Some(s) = self.swatches.get(key).filter(|_| !key.is_empty()) else { return Ok(None) };
        let tint = tint.filter(|t| t.is_finite() && *t >= 0.).map_or(1., |v| v.min(100.) / 100.);
        let mut remaining = max_stops;
        self.resolve(s, tint, 0, &mut remaining)
    }
    /// Whether a reference explicitly selects no paint.
    pub fn is_no_color(&self, key: &str) -> bool {
        matches!(key, "" | "n" | "Swatch/None")
            || self.swatches.get(key).is_some_and(|s| matches!(s.paint, Paint::None))
    }
}
