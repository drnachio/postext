use super::{
    Cmyk, Lab, OutputTransform, PrintPolicy, Separation,
    inks::{KEYS, NAMES, defaults_to_overprint, key},
};
use crate::{Color, Error, Result};
use serde_json::Value;

/// One allowed press colorant. Process indices are ordered C, M, Y, K.
#[derive(Clone, Debug)]
pub struct Plate {
    /// Name after applying aliases.
    pub name: String,
    /// Index in a CMYK value or None for a named ink.
    pub process: Option<usize>,
    /// Full-strength process equivalent. An absent value merits a warning.
    pub alternate: Option<Cmyk>,
    /// Request overprint.
    pub overprint: bool,
    /// Optional tone curve in percent, ordered by input.
    pub curve: Vec<(f64, f64)>,
}
/// Restricted set of printing plates. Empty means unrestricted process output.
#[derive(Clone, Debug, Default)]
pub struct Plates {
    /// Output order.
    pub inks: Vec<Plate>,
    /// One or two indices for grayscale or duotone output.
    pub images: Vec<usize>,
}
/// Best fit for artwork in a restricted ink job.
#[derive(Clone, Debug, PartialEq)]
pub struct Mix {
    /// Indices into the job's plates and their coverage from zero to one.
    pub tints: Vec<(usize, f64)>,
    /// CIE76 distance rounded to a tenth.
    pub delta_e: f64,
    /// True if the requested ink was not directly available.
    pub projected: bool,
}
fn round4(x: f64) -> f64 {
    (x * 10000.).round() / 10000.
}
fn channel(s: &str) -> Option<usize> {
    NAMES.iter().position(|&n| n.eq_ignore_ascii_case(s.trim()))
}
fn name(s: &str, p: &PrintPolicy) -> String {
    if let Some(i) = channel(s) {
        return NAMES[i].into();
    }
    p.entry(s).filter(|e| !e.process).map_or_else(|| s.trim().into(), |e| e.name.clone())
}
fn strings(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}
impl Plates {
    pub(super) fn resolve(data: &Value, p: &PrintPolicy) -> Self {
        let mut out = Self::default();
        for given in strings(&data["inks"]) {
            let name = name(given, p);
            if out.index(&name).is_some() {
                continue;
            }
            let process = channel(given);
            let ink = p.entry(&name);
            let spot = p.spots().find(|(_, s)| key(&s.name) == key(&name)).map(|(_, s)| s);
            let alternate = if let Some(i) = process {
                let mut c = [0.; 4];
                c[i] = 1.;
                Some(c)
            } else {
                ink.and_then(|e| e.alternate).or_else(|| spot.map(|s| s.alternate))
            };
            let overprint = process.is_none()
                && ink.and_then(|e| e.overprint).unwrap_or_else(|| match spot {
                    Some(s) => s.overprint,
                    None => defaults_to_overprint(ink.and_then(|e| e.finish)),
                });
            out.inks.push(Plate { name, process, alternate, overprint, curve: vec![] });
        }
        if out.inks.is_empty() {
            return out;
        }
        for s in strings(&data["images"]) {
            if let Some(i) = out.index(&name(s, p))
                && !out.images.contains(&i)
            {
                out.images.push(i)
            }
            if out.images.len() == 2 {
                break;
            }
        }
        if out.images.is_empty() {
            out.images.push(out.inks.iter().position(|i| i.process == Some(3)).unwrap_or(0))
        }
        for (s, points) in data["curves"].as_object().into_iter().flatten() {
            if let Some(i) = out.index(&name(s, p)) {
                let curve = &mut out.inks[i].curve;
                for pt in points.as_array().into_iter().flatten() {
                    if let (Some(a), Some(b)) = (pt[0].as_f64(), pt[1].as_f64()) {
                        curve.push((a.clamp(0., 100.), b.clamp(0., 100.)))
                    }
                }
                curve.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        out
    }
    /// Match a resolved ink name, ignoring case and repeated spaces.
    pub fn index(&self, name: &str) -> Option<usize> {
        let k = key(name);
        self.inks.iter().position(|i| key(&i.name) == k)
    }
    /// Process channels above the print tolerance and absent from the job.
    pub fn missing(&self, c: Cmyk) -> Vec<&'static str> {
        (0..4).filter(|&j| c[j] > 0.0005 && !self.inks.iter().any(|i| i.process == Some(j))).map(|j| KEYS[j]).collect()
    }
    /// The ink of picture plate `n` for each tone, 0 for paper and 255 for
    /// the darkest shadow. Without a curve of its own, one plate follows the
    /// tone, and of two the first takes the shadows and the second the
    /// middle tones.
    #[cfg(all(feature = "pdf", feature = "raster"))]
    pub(crate) fn tone_curve(&self, n: usize) -> [u8; 256] {
        let own = self.images.get(n).map_or(&[][..], |&i| &self.inks[i].curve);
        let points: &[(f64, f64)] = match (own, self.images.len(), n) {
            ([_, ..], _, _) => own,
            (_, 0 | 1, _) => &[(0., 0.), (100., 100.)],
            (_, _, 0) => &[(0., 0.), (40., 10.), (75., 50.), (100., 100.)],
            _ => &[(0., 0.), (30., 25.), (70., 60.), (100., 75.)],
        };
        std::array::from_fn(|t| {
            let t = t as f64 / 2.55;
            let next = points.partition_point(|p| p.0 < t);
            let ink = match (next.checked_sub(1).map(|i| points[i]), points.get(next)) {
                (None, Some(p)) => p.1,
                (Some(p), None) => p.1,
                (Some(a), Some(b)) => a.1 + (t - a.0) / (b.0 - a.0) * (b.1 - a.1),
                (None, None) => t,
            };
            (ink.clamp(0., 100.) * 2.55).round() as u8
        })
    }
    /// Sum the process equivalents and clamp the result.
    pub fn alternate(&self, tints: &[(usize, f64)]) -> Cmyk {
        let mut out = [0.; 4];
        for &(i, t) in tints {
            let Some(plate) = self.inks.get(i) else { continue };
            for (p, a) in out.iter_mut().zip(plate.alternate.unwrap_or([0., 0., 0., 1.])) {
                *p += a * t
            }
        }
        out.map(|v| round4(v.clamp(0., 1.)))
    }
    fn project(&self, target: Lab, tr: &OutputTransform) -> Result<Mix> {
        // Bound the quadratic pair search on untrusted manifests.
        if self.inks.len() > 64 {
            return Err(Error::Limit("plate projection (64 inks)"));
        }
        let mut d = target.delta_e(Lab { l: 100., a: 0., b: 0. });
        let mut best = vec![];
        let mut consider = |ix: &[usize]| {
            let cost = |ts: [f64; 2]| {
                let values = [(ix[0], ts[0]), (ix.get(1).copied().unwrap_or(0), ts[1])];
                let alt = self.alternate(&values[..ix.len()]);
                tr.to_lab(alt, false).delta_e(target)
            };
            let (mut t, mut e) = if ix.len() == 1 { ([0.5, 0.], cost([0.5, 0.])) } else { ([0., 0.], f64::INFINITY) };
            if ix.len() == 1 {
                let mut a = 0.;
                while a <= 1.0001 {
                    let v = [a, 0.];
                    let err = cost(v);
                    if err < e {
                        e = err;
                        t = v
                    }
                    a += 0.05;
                }
            } else {
                for a in 0..=10 {
                    for b in 0..=10 {
                        let v = [a as f64 / 10., b as f64 / 10.];
                        let err = cost(v);
                        if err < e {
                            e = err;
                            t = v
                        }
                    }
                }
            }
            let mut step = 0.05;
            while step >= 0.002 {
                loop {
                    let mut moved = false;
                    for k in 0..ix.len() {
                        for dir in [1., -1.] {
                            let mut v = t;
                            v[k] = (v[k] + dir * step).clamp(0., 1.);
                            if v[k] == t[k] {
                                continue;
                            }
                            let err = cost(v);
                            if err < e - 1e-6 {
                                e = err;
                                t = v;
                                moved = true
                            }
                        }
                    }
                    if !moved {
                        break;
                    }
                }
                step *= 0.5;
            }
            if e < d - if ix.len() == 1 { 0. } else { 0.5 } {
                d = e;
                best = ix.iter().copied().zip(t.map(round4)).filter(|&(_, v)| v > 0.).collect()
            }
        };
        for i in 0..self.inks.len() {
            consider(&[i])
        }
        for i in 0..self.inks.len() {
            for j in i + 1..self.inks.len() {
                consider(&[i, j])
            }
        }
        Ok(Mix { tints: best, delta_e: (d * 10.).round() / 10., projected: true })
    }
}
impl PrintPolicy {
    /// Preserve available channels, otherwise minimize the Lab distance
    /// using one or two of the available inks.
    pub fn mix(&self, swatch: Color, tr: &OutputTransform) -> Result<Mix> {
        self.mix_paint(swatch, tr, self.authored(swatch))
    }
    pub(crate) fn mix_paint(&self, swatch: Color, tr: &OutputTransform, paint: Option<&Separation>) -> Result<Mix> {
        let pl = &self.plates;
        if pl.inks.is_empty() {
            return Err(Error::Configuration("no restricted plates".into()));
        }
        let exact = |tints| Ok(Mix { tints, delta_e: 0., projected: false });
        let target = match paint {
            Some(Separation::Spot(s)) => {
                if let Some(j) = pl.index(&s.name) {
                    return exact(vec![(j, s.tint)]);
                }
                tr.to_lab(s.process(), false)
            }
            Some(Separation::Process(c)) => {
                if pl.missing(*c).is_empty() {
                    return exact(
                        pl.inks
                            .iter()
                            .enumerate()
                            .filter_map(|(i, p)| p.process.map(|k| (i, c[k])))
                            .filter(|&(_, v)| v > 0.)
                            .collect(),
                    );
                }
                tr.to_lab(*c, false)
            }
            None => {
                if self.options.preserve_neutrals
                    && swatch.r == swatch.g
                    && swatch.g == swatch.b
                    && let Some(i) = pl.inks.iter().position(|p| p.process == Some(3))
                {
                    return exact(vec![(i, tr.from_rgb(swatch.channels())[3])]);
                }
                Lab::from_rgb(swatch.channels())
            }
        };
        pl.project(target, tr)
    }
}
