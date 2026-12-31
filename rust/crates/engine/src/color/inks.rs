//! Press policy is shared by preflight, proofing and output. A swatch is
//! identified by its display RGB, independent of transparency.
pub(crate) mod separate;
use super::{Cmyk, Intent, OutputTransform, PressProfile, TransformOptions};
use crate::{Color, Document, Result};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

impl Color {
    /// Opaque swatch for plate selection.
    pub fn opaque(self) -> Self {
        Self { a: 255, ..self }
    }
    /// Lowercase RGB, without alpha.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    /// Display colour in lowercase CSS hex notation with alpha when non-opaque.
    /// The channels are independent of any print profile.
    pub fn css_hex(self) -> String {
        if self.a == 255 { self.hex() } else { format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a) }
    }
    /// Normalized sRGB components.
    pub fn channels(self) -> [f64; 3] {
        [self.r, self.g, self.b].map(|n| n as f64 / 255.)
    }
}

pub(crate) fn key(n: &str) -> String {
    n.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
pub(crate) const NAMES: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];
pub(crate) const KEYS: [&str; 4] = ["c", "m", "y", "k"];
fn percent(v: &Value, d: f64) -> f64 {
    v.as_f64().unwrap_or(d * 100.).clamp(0., 100.) / 100.
}
fn inks(v: &Value, d: Cmyk) -> Cmyk {
    std::array::from_fn(|i| percent(&v[KEYS[i]], d[i]))
}

fn finish(v: &Value) -> Option<(&'static str, Option<&'static str>)> {
    let k = ["metallic", "foil", "fluorescent", "white", "varnish"].into_iter().find(|k| v["kind"] == *k)?;
    let sheen = if matches!(k, "fluorescent" | "white") {
        None
    } else {
        Some(match v["sheen"].as_str() {
            Some("softTouch") if k == "varnish" => "softTouch",
            Some("matte") => "matte",
            Some("satin") => "satin",
            Some("gloss") => "gloss",
            _ if k == "metallic" => "satin",
            _ => "gloss",
        })
    };
    Some((k, sheen))
}
pub(super) fn defaults_to_overprint(f: Option<(&str, Option<&str>)>) -> bool {
    matches!(f, Some(("white" | "varnish", _)))
}
/// One named separation. Its alternate is at full strength.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// Output name after applying the ink table.
    pub name: String,
    /// Full-strength process equivalent.
    pub alternate: Cmyk,
    /// Fraction of this plate to print.
    pub tint: f64,
    /// Leave other colorants in place.
    pub overprint: bool,
    /// Finish kind and resolved sheen, if applicable.
    pub finish: Option<(&'static str, Option<&'static str>)>,
}
impl Spot {
    /// Process equivalent after applying tint, in ten-thousandths.
    pub fn process(&self) -> Cmyk {
        self.alternate.map(|x| (x * 100. * self.tint * 100.).round() / 10000.)
    }
    fn read(value: &Value, table: &[Ink]) -> Option<(Self, bool)> {
        let name = value["name"].as_str()?.trim();
        if name.is_empty() || !value["cmyk"].is_object() {
            return None;
        }
        let own = finish(&value["finish"]);
        let over = value["overprint"].as_bool().unwrap_or(defaults_to_overprint(own));
        let ink = lookup(table, name);
        let f = ink.and_then(|i| i.finish);
        let s = Spot {
            name: ink.map_or_else(|| name.into(), |i| i.name.clone()),
            alternate: ink.and_then(|i| i.alternate).unwrap_or_else(|| inks(&value["cmyk"], [0.; 4])),
            tint: percent(&value["tint"], 1.),
            overprint: ink.and_then(|i| i.overprint).unwrap_or(over || defaults_to_overprint(f)),
            finish: f.or(own),
        };
        Some((s, ink.is_some_and(|i| i.process)))
    }
}
/// An authored process separation or a spot plate.
#[derive(Clone, Debug, PartialEq)]
pub enum Separation {
    /// Exact CMYK rather than a new RGB conversion.
    Process(Cmyk),
    /// A named colorant.
    Spot(Spot),
}
#[derive(Clone, Debug)]
pub(crate) struct Ink {
    pub name: String,
    pub keys: Vec<String>,
    pub process: bool,
    pub alternate: Option<Cmyk>,
    pub overprint: Option<bool>,
    pub finish: Option<(&'static str, Option<&'static str>)>,
}
fn lookup<'a>(table: &'a [Ink], name: &str) -> Option<&'a Ink> {
    if table.is_empty() {
        return None;
    }
    let k = key(name);
    table.iter().find(|i| i.keys.contains(&k))
}
fn table(v: &Value) -> Vec<Ink> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let name = v["name"].as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let mut keys = vec![key(name)];
            keys.extend(
                v["aliases"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(key)
                    .filter(|s| !s.is_empty()),
            );
            Some(Ink {
                name: v["pdfName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(name).into(),
                keys,
                process: v["output"] == "process",
                alternate: v["cmyk"].is_object().then(|| inks(&v["cmyk"], [0.; 4])),
                overprint: v["overprint"].as_bool(),
                finish: finish(&v["finish"]),
            })
        })
        .collect()
}
/// Resolved ink policy. The object can be retained across pages, exports
/// and preflight operations using the same style sheet.
#[derive(Clone, Debug)]
pub struct PrintPolicy {
    /// Selected PDF standard, "none" for a name that is not known. That
    /// value does not request CMYK.
    pub standard: String,
    /// Output profile identifier, or "custom".
    pub profile: String,
    /// Total area coverage in percent.
    pub ink_limit: f64,
    /// Optional rich black for large fills.
    pub rich_black: Option<Cmyk>,
    /// Minimum physical size for rich black, in layout pixels.
    pub rich_black_min: f64,
    /// Convert RGB bitmaps to process colors at output.
    pub convert_images: bool,
    /// How the colours of pictures are read, as declared.
    #[cfg_attr(not(all(feature = "pdf", feature = "raster")), allow(dead_code))]
    pub(crate) pictures: Value,
    /// Overprint K-only black.
    pub overprint_black: bool,
    /// Rendering intent, neutral and black-point handling.
    pub options: TransformOptions,
    /// Selected printing plates and their image mappings.
    pub plates: super::Plates,
    pub(crate) table: Vec<Ink>,
    pub(crate) order: Vec<Color>,
    pub(crate) overprint: Vec<Color>,
    colors: HashMap<Color, Separation>,
    custom: Option<String>,
}
impl PrintPolicy {
    /// Resolve the print section and collect the authored colorants. No
    /// profile is loaded until a transform is explicitly requested.
    pub fn resolve(settings: &Value, dpi: f64) -> Self {
        Self::resolved(&separate::separate(settings), dpi)
    }
    pub(crate) fn resolved(settings: &Value, dpi: f64) -> Self {
        let p = &settings["print"];
        let b = &p["black"];
        let profile = p["outputProfile"].as_str().unwrap_or("fogra39");
        let custom = (profile == "custom").then(|| p["customProfile"]["fileId"].as_str()).flatten();
        let press = PressProfile::find(profile);
        let limit = press
            .map(|v| v.ink_limit)
            .or_else(|| custom.and_then(|_| p["customProfile"]["inkLimit"].as_f64()))
            .unwrap_or(300.);
        let mut policy = Self {
            standard: p["standard"].as_str().filter(|s| matches!(*s, "pdfx1a" | "pdfx4")).unwrap_or("none").into(),
            profile: if press.is_some() || custom.is_some() { profile } else { "fogra39" }.into(),
            ink_limit: p["inkLimit"].as_f64().unwrap_or(limit),
            rich_black: (b["richBlack"] != false).then(|| inks(&b["richBlackColor"], [0.6, 0.4, 0.4, 1.])),
            rich_black_min: crate::style::dim(&b["richBlackMinSize"], dpi, 0., dpi * 6. / 25.4),
            overprint_black: b["overprint"] != false,
            pictures: p["imageColor"].clone(),
            convert_images: p["convertImages"] != false,
            options: TransformOptions {
                intent: match p["renderingIntent"].as_str() {
                    Some("absolute") => Intent::Absolute,
                    Some("saturation") => Intent::Saturation,
                    Some("perceptual") => Intent::Perceptual,
                    _ => Intent::Relative,
                },
                preserve_neutrals: b["kOnlyNeutrals"] != false,
                black_point_compensation: p["blackPointCompensation"] != false,
            },
            table: table(&p["inks"]),
            colors: HashMap::new(),
            order: vec![],
            overprint: vec![],
            custom: custom.map(str::to_string),
            plates: Default::default(),
        };
        let mut work = vec![settings];
        let mut seen = HashSet::new();
        while let Some(v) = work.pop() {
            if let Some(hex) = v["hex"].as_str().filter(|s| s.starts_with('#') && s.len() >= 7)
                && let Some(color) = hex.get(..7).and_then(Color::from_hex)
                && v["model"].is_string()
            {
                if v["overprint"] == true && !policy.overprint.contains(&color) {
                    policy.overprint.push(color)
                }
                let s = match v["model"].as_str() {
                    Some("spot") if !seen.contains(&color) => {
                        let Some((spot, process)) = Spot::read(&v["spot"], &policy.table) else { continue };
                        seen.insert(color);
                        if process { Separation::Process(spot.process()) } else { Separation::Spot(spot) }
                    }
                    Some("cmyk") if v["cmyk"].is_object() && !policy.colors.contains_key(&color) => {
                        Separation::Process(inks(&v["cmyk"], [0.; 4]))
                    }
                    _ => continue,
                };
                if policy.colors.insert(color, s).is_none() {
                    policy.order.push(color)
                }
                continue;
            }
            if let Some(map) = v.as_object() {
                work.extend(map.values().filter(|v| v.is_object() || v.is_array()).rev())
            } else if let Some(a) = v.as_array() {
                work.extend(a.iter().filter(|v| v.is_object() || v.is_array()).rev())
            }
        }
        policy.plates = super::Plates::resolve(&p["plates"], &policy);
        policy
    }
    /// Load the project ICC file or a bundled profile. Applications can
    /// instead supply a transform built from their own profile bytes.
    pub fn transform(&self, doc: &Document) -> Result<OutputTransform> {
        let profile = if let Some(file) = &self.custom {
            super::IccProfile::parse(doc.file(file)?)?
        } else {
            PressProfile::find(&self.profile).ok_or_else(|| crate::Error::Resource(self.profile.clone()))?.load()?
        };
        OutputTransform::new(profile, self.options)
    }
    pub(crate) fn entry(&self, n: &str) -> Option<&Ink> {
        lookup(&self.table, n)
    }
    /// Look up the ink for an opaque or translucent display color.
    pub fn authored(&self, color: Color) -> Option<&Separation> {
        self.colors.get(&color.opaque())
    }
    /// Named swatches in declaration order.
    pub fn spots(&self) -> impl Iterator<Item = (Color, &Spot)> {
        self.order.iter().filter_map(|&c| match self.colors.get(&c)? {
            Separation::Spot(s) => Some((c, s)),
            _ => None,
        })
    }
    /// The SVG names the ink, independently of its fallback colour.
    #[cfg(all(feature = "pdf", feature = "raster"))]
    pub(crate) fn drawing_ink(&self, tr: &OutputTransform, color: Color, name: &str, tint: f64) -> Separation {
        let entry = self.entry(name);
        let process = || tr.from_rgb(color.channels());
        if entry.is_some_and(|e| e.process) {
            return Separation::Process(process());
        }
        let name = entry.map_or(name, |e| &e.name);
        let plate = key(name);
        if let Some((_, s)) = self.spots().find(|(_, s)| key(&s.name) == plate) {
            return Separation::Spot(Spot { tint, ..s.clone() });
        }
        let finish = entry.and_then(|e| e.finish);
        let alternate =
            entry.and_then(|e| e.alternate).unwrap_or_else(|| process().map(|n| (n * 1000.).round() / 1000.));
        let overprint = entry.and_then(|e| e.overprint).unwrap_or_else(|| defaults_to_overprint(finish));
        Separation::Spot(Spot { name: name.to_owned(), alternate, tint, overprint, finish })
    }
    /// Request overprinting for this colorant.
    pub fn overprints(&self, color: Color) -> bool {
        self.overprint.contains(&color.opaque())
            || matches!(self.authored(color),Some(Separation::Spot(s)) if s.overprint)
    }
    /// Resolve authored colorants before falling back to an ICC conversion.
    pub fn process(&self, color: Color, t: Option<&OutputTransform>) -> Option<Cmyk> {
        match self.authored(color) {
            Some(Separation::Process(v)) => Some(*v),
            Some(Separation::Spot(s)) => Some(s.process()),
            None => t.map(|t| t.from_rgb(color.channels())),
        }
    }
}

/// Return a diagnostic code for names with special meaning in PDF.
pub fn ink_name_problem(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "all" | "none" => Some("reserved"),
        "cyan" | "magenta" | "yellow" | "black" => Some("process"),
        _ if name.bytes().any(|b| b.is_ascii_control()) => Some("control"),
        _ if name.len() > 127 => Some("tooLong"),
        _ => None,
    }
}
/// Make a legal PDF ink name, preserving Unicode at the byte limit.
pub fn printable_ink_name(name: &str) -> String {
    let mut s: String = name.chars().filter(|c| !c.is_ascii_control()).collect();
    s = s.trim().to_string();
    if s.is_empty() {
        return "Spot".to_string();
    }
    if matches!(ink_name_problem(&s), Some("reserved" | "process")) {
        s.push_str(" ink")
    }
    if s.len() > 127 {
        let h = name.encode_utf16().fold(0x811c9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x01000193));
        let mut cut = 121;
        while !s.is_char_boundary(cut) {
            cut -= 1
        }
        s = format!("{} ~{:04x}", s[..cut].trim_end(), (h ^ (h >> 16)) & 0xffff)
    }
    s
}
