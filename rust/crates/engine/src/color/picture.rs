//! Which profile reads the pixels of a picture, and the ink they become.
use super::{
    Cmyk, ColorSpace, D50, IccProfile, Intent, Lab, OutputTransform, SeparationLut, TransformOptions, linear_to_srgb,
    srgb_to_linear, unit,
};
use crate::{CancellationToken, Result};
use serde_json::Value;
use std::collections::HashMap;

/// How the tones of a gray picture reach the black plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GrayGain {
    /// Its values, or a separation of them.
    Keep,
    /// The lightness of the black ramp of the press.
    Profile,
    /// Compensate this growth of the dot at half tone.
    Dot(f64),
}
/// `print.imageColor`, with what a picture says for itself.
#[derive(Clone, Debug)]
pub(crate) struct ImageColor {
    pub embedded: bool,
    /// Name and file of the profile that every RGB picture is read with.
    pub assigned: Option<(String, String)>,
    pub gray: GrayGain,
    pub convert_cmyk: bool,
}
impl ImageColor {
    pub fn resolve(book: &Value, own: &Value) -> Self {
        let field = |k: &str| own.get(k).filter(|v| !v.is_null()).unwrap_or(&book[k]);
        let assigned = field("assignedRgbProfile");
        Self {
            embedded: field("embeddedProfile") == "use",
            assigned: assigned["fileId"]
                .as_str()
                .filter(|f| !f.is_empty())
                .map(|f| (assigned["name"].as_str().unwrap_or(f).into(), f.into())),
            gray: match field("grayDotGain") {
                v if v == "profile" => GrayGain::Profile,
                v => v.as_f64().map_or(GrayGain::Keep, |g| GrayGain::Dot(g.clamp(0., 50.))),
            },
            convert_cmyk: field("cmykProfile") == "convert",
        }
    }
    /// The profile that reads these channels. None is sRGB, or ink and gray
    /// as they are.
    pub fn source(
        &self,
        space: ColorSpace,
        embedded: Option<IccProfile>,
        assigned: Option<IccProfile>,
    ) -> Option<IccProfile> {
        if space == ColorSpace::Rgb && assigned.is_some() {
            return assigned;
        }
        embedded.filter(|p| {
            self.embedded
                && p.info().color_space == space
                && !(space == ColorSpace::Rgb && is_srgb(&p.info().description))
        })
    }
}

fn is_srgb(description: &str) -> bool {
    let name = description.to_ascii_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let alone =
        |(at, s): (usize, &str)| !word(name[..at].chars().next_back()) && !word(name[at + s.len()..].chars().next());
    name.match_indices("srgb").any(alone) || {
        let bare: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        bare.contains("iec61966-2.1") || bare.contains("iec61966-2-1")
    }
}

/// Points on each side of the table from one press to another.
const GRID: usize = 9;

/// Tables from the pixels of pictures to one press, made when first used.
pub(crate) struct PictureInks {
    /// The black generation of the profile, for tones.
    tones: OutputTransform,
    /// Neutral colours on black alone.
    neutral: OutputTransform,
    rgb: HashMap<u32, SeparationLut>,
    gray: HashMap<(u32, u64), [u8; 256]>,
    cmyk: HashMap<u32, Vec<Cmyk>>,
}
fn id(source: Option<&IccProfile>) -> u32 {
    source.map_or(0, |p| p.info().fingerprint)
}
impl PictureInks {
    pub fn new(press: &OutputTransform) -> Self {
        let with = |preserve_neutrals| press.adjusted(TransformOptions { preserve_neutrals, ..press.options() });
        Self {
            tones: with(false),
            neutral: with(true),
            rgb: HashMap::new(),
            gray: HashMap::new(),
            cmyk: HashMap::new(),
        }
    }
    /// Replace straight RGBA with the four press inks. The caller has
    /// already saved the alpha channel or flattened the picture.
    pub fn separate(&mut self, rgba: &mut [u8], source: Option<&IccProfile>, cancel: &CancellationToken) -> Result<()> {
        let lut = match self.rgb.entry(id(source)) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(SeparationLut::through(&self.tones, source, 33, cancel)?)
            }
        };
        // The LUT reads a separate input slice. Reuse a small tile and
        // discard its alpha instead of allocating two full image planes.
        const TILE: usize = 32 * 1024;
        let size = rgba.len().min(TILE);
        let mut out = vec![0; size];
        let mut alpha = vec![0; size / 4];
        for chunk in rgba.chunks_mut(TILE) {
            cancel.check()?;
            let samples = &mut out[..chunk.len()];
            lut.apply(chunk, samples, Some(&mut alpha[..chunk.len() / 4]))?;
            chunk.copy_from_slice(samples);
        }
        Ok(())
    }
    /// What each value of a gray picture is on the black plate, 255 for
    /// paper.
    pub fn gray(&mut self, source: Option<&IccProfile>, gain: GrayGain) -> [u8; 256] {
        let key = match gain {
            GrayGain::Keep => return std::array::from_fn(|i| i as u8),
            GrayGain::Profile => u64::MAX,
            GrayGain::Dot(g) => g.to_bits(),
        };
        let neutral = &self.neutral;
        *self.gray.entry((id(source), key)).or_insert_with(|| {
            let solid = neutral.to_lab([0., 0., 0., 1.], false).to_xyz(D50)[1];
            std::array::from_fn(|i| {
                let y = unit(luminance(source, [i as f64 / 255.; 3]));
                let k = if let GrayGain::Dot(gain) = gain {
                    // The dot k prints as k + 4g·k(1 - k).
                    let area = unit((1. - y) / (1. - solid));
                    let g = gain / 100.;
                    if g == 0. {
                        area
                    } else {
                        let b = 1. + 4. * g;
                        (b - (b * b - 16. * g * area).max(0.).sqrt()) / (8. * g)
                    }
                } else {
                    neutral.from_rgb([linear_to_srgb(y); 3])[3]
                };
                ((1. - unit(k)) * 255.).round() as u8
            })
        })
    }
    /// Whether this ink was mixed for another press.
    pub fn foreign(&self, source: &IccProfile) -> bool {
        source.info().color_space == ColorSpace::Cmyk
            && source.info().fingerprint != self.tones.profile().info().fingerprint
    }
    /// Separate ink again. Black alone stays alone, as dark as it printed.
    pub fn convert(&mut self, data: &mut [u8], source: &IccProfile) -> Result<()> {
        let intent = self.tones.options().intent;
        let table = match self.cmyk.entry(id(Some(source))) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let mut table = Vec::with_capacity(GRID.pow(4));
                for i in 0..GRID.pow(4) {
                    let v: Cmyk =
                        std::array::from_fn(|c| (i / GRID.pow(3 - c as u32) % GRID) as f64 / (GRID - 1) as f64);
                    let xyz = source.device_to_xyz(&v, intent)?;
                    table.push(if v[..3] == [0.; 3] {
                        [0., 0., 0., self.tones.k_only_for(Lab::from_xyz(xyz, D50).l)]
                    } else {
                        self.tones.from_xyz(xyz)
                    });
                }
                e.insert(table)
            }
        };
        let mut memo = HashMap::<[u8; 4], [u8; 4]>::new();
        for px in data.as_chunks_mut::<4>().0 {
            if memo.len() > 1 << 16 {
                memo.clear();
            }
            *px = *memo.entry(*px).or_insert_with(|| {
                let at = px.map(|v| f64::from(v) / 255. * (GRID - 1) as f64);
                let low = at.map(|v| (v as usize).min(GRID - 2));
                let mut out = [0.; 4];
                for corner in 0..16usize {
                    let bit = |c: usize| corner >> (3 - c) & 1;
                    let weight: f64 = (0..4)
                        .map(|c| {
                            let part = at[c] - low[c] as f64;
                            if bit(c) == 1 { part } else { 1. - part }
                        })
                        .product();
                    let node = (0..4).fold(0, |n, c| n * GRID + low[c] + bit(c));
                    if weight > 0. {
                        out.iter_mut().zip(table[node]).for_each(|(o, v)| *o += weight * v);
                    }
                }
                out.map(|v| (unit(v) * 255.).round() as u8)
            });
        }
        Ok(())
    }
}

/// Light that a pixel gives back, 1 for paper.
fn luminance(source: Option<&IccProfile>, rgb: [f64; 3]) -> f64 {
    let xyz = source.and_then(|p| p.device_to_xyz(&rgb[..p.info().color_space.channels()], Intent::Relative).ok());
    xyz.map_or_else(
        || {
            let [r, g, b] = rgb.map(srgb_to_linear);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        },
        |v| v[1],
    )
}

/// RGBA pixels as the ink of a few plates. Each plate has its own curve
/// over the darkness of a pixel.
pub(crate) fn plate_tones(rgba: &[u8], curves: &[[u8; 256]], source: Option<&IccProfile>) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len() / 4 * curves.len());
    let source = source.filter(|p| p.info().color_space != ColorSpace::Cmyk);
    let linear: [f64; 256] = std::array::from_fn(|i| srgb_to_linear(i as f64 / 255.));
    let mut memo = HashMap::<[u8; 3], u8>::new();
    let tone = |y: f64| {
        let l = Lab::from_xyz([y * D50[0], y, y * D50[2]], D50).l;
        (unit(1. - l / 100.) * 255.).round() as u8
    };
    for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
        if memo.len() > 1 << 16 {
            memo.clear();
        }
        let tone = *memo.entry([r, g, b]).or_insert_with(|| {
            tone(match source {
                None => {
                    0.2126 * linear[usize::from(r)] + 0.7152 * linear[usize::from(g)] + 0.0722 * linear[usize::from(b)]
                }
                source => luminance(source, [r, g, b].map(|v| f64::from(v) / 255.)),
            })
        });
        out.extend(curves.iter().map(|c| c[usize::from(tone)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::PressProfile;

    fn load(name: &str) -> IccProfile {
        PressProfile::find(name).unwrap().load().unwrap()
    }
    fn near(ours: &[u8], theirs: &[u8]) {
        let far = ours.iter().zip(theirs).any(|(a, b)| a.abs_diff(*b) > 1);
        assert!(ours.len() == theirs.len() && !far, "{ours:?} {theirs:?}");
    }
    const PIXELS: [u8; 16] = [200, 30, 30, 255, 255, 255, 255, 255, 128, 128, 128, 255, 20, 60, 140, 255];

    // The expected values come from 1.x with the same profiles.
    #[test]
    fn pictures_get_the_ink_of_the_reference() {
        let press = OutputTransform::new(load("fogra39"), TransformOptions::default()).unwrap();
        let mut inks = PictureInks::new(&press);
        let mut cmyk = PIXELS;
        inks.separate(&mut cmyk, None, &CancellationToken::new()).unwrap();
        near(&cmyk, &[1, 244, 227, 40, 0, 0, 0, 0, 128, 104, 103, 45, 244, 196, 0, 32]);
        for (gain, expected) in [
            (GrayGain::Keep, [0, 32, 64, 128, 200, 255]),
            (GrayGain::Profile, [0, 22, 54, 115, 192, 255]),
            (GrayGain::Dot(0.), [0, 0, 7, 50, 145, 255]),
            (GrayGain::Dot(15.), [0, 0, 16, 84, 177, 255]),
            (GrayGain::Dot(30.), [43, 43, 66, 127, 198, 255]),
        ] {
            let table = inks.gray(None, gain);
            near(&[0, 32, 64, 128, 200, 255].map(|i: usize| table[i]), &expected);
        }
        let other = load("gracol2006");
        assert!(inks.foreign(&other) && !inks.foreign(press.profile()));
        let mut ink = [0, 0, 0, 128, 100, 60, 20, 10, 255, 255, 0, 0, 0, 0, 0, 0];
        inks.convert(&mut ink, &other).unwrap();
        near(&ink, &[0, 0, 0, 135, 107, 67, 29, 7, 238, 215, 0, 32, 0, 0, 0, 0]);
    }

    #[test]
    fn a_job_of_two_inks_sets_mono_and_duotones() {
        let settings = |images: Value| {
            serde_json::json!({"print":{"plates":{"inks":["Black","PANTONE 286 C"],"images":images}},
                "link":{"hex":"#0033a0","model":"spot","spot":{"name":"PANTONE 286 C","cmyk":{"c":100,"m":66,"k":2}}}})
        };
        let tones = |images: Value| {
            let plates = crate::color::PrintPolicy::resolve(&settings(images), 72.).plates;
            let curves: Vec<_> = (0..plates.images.len()).map(|n| plates.tone_curve(n)).collect();
            plate_tones(&PIXELS, &curves, None)
        };
        near(&tones(Value::Null), &[145, 0, 118, 185]);
        near(&tones(serde_json::json!(["Black", "PANTONE 286 C"])), &[75, 124, 0, 0, 44, 100, 120, 156]);
    }

    #[test]
    fn a_profile_is_used_only_when_asked_for() {
        let srgb = IccProfile::parse(crate::color::srgb_profile_bytes()).unwrap();
        let press = load("fogra39");
        let of = |book: Value, own: Value| ImageColor::resolve(&book, &own);
        let using = of(serde_json::json!({"embeddedProfile":"use","grayDotGain":80}), Value::Null);
        assert_eq!(using.gray, GrayGain::Dot(50.));
        assert!(using.source(ColorSpace::Cmyk, Some(press.clone()), None).is_some());
        // Pixels that are sRGB anyway, and a profile of other channels.
        assert!(using.source(ColorSpace::Rgb, Some(srgb.clone()), None).is_none());
        assert!(using.source(ColorSpace::Gray, Some(srgb.clone()), None).is_none());
        assert!(using.source(ColorSpace::Rgb, None, Some(srgb.clone())).is_some());
        let own = of(serde_json::json!({"embeddedProfile":"use"}), serde_json::json!({"embeddedProfile":"ignore"}));
        assert!(own.source(ColorSpace::Cmyk, Some(press), None).is_none());
        for (name, yes) in [("sRGB IEC61966-2.1", true), ("My sRGB", true), ("IEC 61966-2-1", true), ("esRGBx", false)]
        {
            assert_eq!(is_srgb(name), yes, "{name}");
        }
    }
}
