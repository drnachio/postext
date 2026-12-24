//! Use the same authored plate policy as PDF and preflight. An RGB
//! fallback stays in RGB unless the author supplied a process recipe.
use super::{
    defaults,
    markup::{Attr, N, numbers, part},
};
use crate::publication::holes::DieLine;
use crate::{
    Color,
    color::{PrintPolicy, Separation, Spot},
};
use indexmap::IndexMap;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    sync::Arc,
};

#[derive(Clone, Debug)]
pub(super) struct Paint {
    pub id: Arc<str>,
    pub opacity: f64,
    pub overprint: bool,
}
impl Paint {
    pub fn id(p: Option<&Self>) -> &str {
        p.map_or("Swatch/None", |p| &*p.id)
    }
    pub fn overprint(out: &mut String, fill: Option<&Self>, stroke: Option<&Self>) {
        if fill.is_some_and(|p| p.overprint) {
            out.push_str(r#" OverprintFill="true""#)
        }
        if stroke.is_some_and(|p| p.overprint) {
            out.push_str(r#" OverprintStroke="true""#)
        }
    }
}

fn parse(css: &str) -> Option<(Color, f64)> {
    if let Some(c) = Color::from_hex(css) {
        return Some((c.opaque(), c.a as f64 / 255.));
    }
    let (kind, values) = css.trim().strip_suffix(')')?.split_once('(')?;
    if !kind.eq_ignore_ascii_case("rgb") && !kind.eq_ignore_ascii_case("rgba") {
        return None;
    }
    let mut nums = values.split([',', ' ', '/', '\t']).filter(|s| !s.is_empty());
    let channel = |s: &str| -> Option<u8> {
        let v =
            if let Some(v) = s.strip_suffix('%') { v.parse::<f64>().ok()? * 255. / 100. } else { s.parse().ok()? };
        v.is_finite().then_some(v.round().clamp(0., 255.) as u8)
    };
    let c = Color::rgb(channel(nums.next()?)?, channel(nums.next()?)?, channel(nums.next()?)?);
    let alpha = match nums.next() {
        Some(s) => {
            if let Some(v) = s.strip_suffix('%') {
                v.parse::<f64>().ok()? / 100.
            } else {
                s.parse().ok()?
            }
        }
        None => 1.,
    };
    (alpha.is_finite() && nums.next().is_none()).then_some((c, alpha.clamp(0., 1.)))
}

struct Swatch {
    name: String,
    values: String,
    space: &'static str,
    spot: bool,
    base: Option<(Arc<str>, f64)>,
    label: String,
}
impl Swatch {
    fn markup(&self, id: &str, out: &mut String) {
        let tag = if self.base.is_some() { "Tint" } else { "Color" };
        let model = if self.spot { "Spot" } else { "Process" };
        let name = if self.base.is_some() { "$ID/" } else { &self.name };
        write!(out,r#"<{tag} Self="{}" Model="{model}" Space="{}" ColorValue="{}" ColorOverride="Normal" AlternateSpace="NoAlternateColor" AlternateColorValue="" Name="{}" ColorEditable="true" ColorRemovable="true" Visible="true" SwatchCreatorID="7937""#,Attr(id),self.space,self.values,Attr(name)).expect("String writer");
        if let Some((base, tint)) = &self.base {
            write!(out, r#" TintValue="{}" BaseColor="{}""#, N(*tint), Attr(base)).expect("String writer")
        }
        if self.label.is_empty() {
            out.push_str("/>")
        } else {
            write!(out, "><Properties><Label>{}</Label></Properties></{tag}>", self.label).expect("String writer")
        }
    }
}

fn kind(ink: &Spot) -> &'static str {
    match ink.finish {
        Some(("varnish", _)) => "Transparent",
        None | Some(("fluorescent", _)) => "Normal",
        _ => "Opaque",
    }
}

fn label(ink: &Spot) -> String {
    let mut out = String::new();
    if let Some((kind, sheen)) = ink.finish {
        let finish = sheen.map_or_else(|| kind.into(), |s| format!("{kind} {s}"));
        write!(out, r#"<KeyValuePair Key="postext:finish" Value="{}"/>"#, Attr(&finish)).expect("String writer")
    }
    if ink.overprint != matches!(ink.finish, Some(("white" | "varnish", _))) {
        write!(out, r#"<KeyValuePair Key="postext:overprint" Value="{}"/>"#, ink.overprint).expect("String writer")
    }
    out
}

pub(super) struct Colors {
    policy: PrintPolicy,
    names: HashSet<String>,
    palette: HashMap<Color, String>,
    swatches: IndexMap<Arc<str>, Swatch>,
    spots: IndexMap<String, (Arc<str>, Spot)>,
    by_color: HashMap<Color, Arc<str>>,
    die: Option<Spot>,
}
impl Colors {
    pub fn new(config: &Value, dpi: f64) -> Self {
        let policy = PrintPolicy::resolve(config, dpi);
        let mut inks = IndexMap::new();
        for (_, s) in policy.spots() {
            inks.entry(s.name.clone()).or_insert_with(|| s.clone());
        }
        for entry in &policy.table {
            if entry.process || entry.finish.is_none() {
                continue;
            }
            inks.entry(entry.name.clone()).or_insert_with(|| Spot {
                name: entry.name.clone(),
                alternate: entry.alternate.unwrap_or_default(),
                tint: 1.,
                finish: entry.finish,
                overprint: entry.overprint.unwrap_or(matches!(entry.finish, Some(("white" | "varnish", _)))),
            });
        }
        let rank: HashMap<_, _> = policy.table.iter().enumerate().map(|(i, e)| (e.name.as_str(), i)).collect();
        inks.sort_by_cached_key(|name, _| rank.get(name.as_str()).copied().unwrap_or(usize::MAX));
        let palette = config["colorPalette"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                Some((Color::from_hex(v["value"]["hex"].as_str()?)?.opaque(), v["name"].as_str()?.to_owned()))
            })
            .collect();
        let names = ["black", "paper", "registration", "none"].map(String::from).into_iter().collect();
        let mut colors = Self {
            policy,
            names,
            palette,
            swatches: IndexMap::new(),
            spots: IndexMap::new(),
            by_color: HashMap::new(),
            die: None,
        };
        for (key, ink) in inks {
            let name = colors.unique(&key);
            let id: Arc<str> = format!("Color/{name}").into();
            let values = numbers(ink.alternate.map(|c| c * 100.));
            colors
                .swatches
                .insert(id.clone(), Swatch { name, values, space: "CMYK", spot: true, base: None, label: label(&ink) });
            colors.spots.insert(key, (id, ink));
        }
        colors
    }
    /// The ink of the die. No colour of the book uses it.
    pub fn die(&mut self, line: &DieLine) -> Arc<str> {
        let name = self.unique(&line.ink);
        let id: Arc<str> = format!("Color/{name}").into();
        let ink = Spot { name: name.clone(), alternate: line.cmyk, tint: 1., overprint: true, finish: None };
        let swatch = Swatch {
            name,
            values: numbers(ink.alternate.map(|c| c * 100.)),
            space: "CMYK",
            spot: true,
            base: None,
            label: r#"<KeyValuePair Key="postext:dieLine" Value="true"/>"#.into(),
        };
        self.swatches.insert(id.clone(), swatch);
        self.die = Some(ink);
        id
    }
    fn unique(&mut self, preferred: &str) -> String {
        let mut name = preferred.to_owned();
        let mut n = 2;
        while !self.names.insert(name.to_lowercase()) {
            name = format!("{preferred} {n}");
            n += 1;
        }
        name
    }
    fn register(&mut self, c: Color) -> Arc<str> {
        let (values, space, fallback) = match self.policy.authored(c) {
            Some(Separation::Spot(s)) => {
                let base = &self.spots[&s.name].0;
                if s.tint >= 1. {
                    return base.clone();
                }
                let ink = &self.swatches[base];
                let tint = s.tint * 100.;
                let name = format!("{} {}%", ink.name, N(tint));
                let id: Arc<str> = format!("Tint/{name}").into();
                let swatch = Swatch {
                    name,
                    values: ink.values.clone(),
                    space: "CMYK",
                    spot: true,
                    base: Some((base.clone(), tint)),
                    label: String::new(),
                };
                self.swatches.insert(id.clone(), swatch);
                return id;
            }
            Some(Separation::Process(cmyk)) => {
                if *cmyk == [0., 0., 0., 1.] {
                    return "Color/Black".into();
                }
                if *cmyk == [0.; 4] {
                    return "Color/Paper".into();
                }
                let v = cmyk.map(|c| c * 100.);
                (numbers(v), "CMYK", format!("C={} M={} Y={} K={}", N(v[0]), N(v[1]), N(v[2]), N(v[3])))
            }
            None => (format!("{} {} {}", c.r, c.g, c.b), "RGB", format!("R={} G={} B={}", c.r, c.g, c.b)),
        };
        let preferred = self.palette.get(&c).cloned().unwrap_or(fallback);
        let name = self.unique(&preferred);
        let id: Arc<str> = format!("Color/{name}").into();
        self.swatches.insert(id.clone(), Swatch { name, values, space, spot: false, base: None, label: String::new() });
        id
    }
    pub fn paint(&mut self, css: &str) -> Option<Paint> {
        let (c, opacity) = parse(css)?;
        if opacity == 0. {
            return None;
        }
        let id = if let Some(id) = self.by_color.get(&c) {
            id.clone()
        } else {
            let id = self.register(c);
            self.by_color.insert(c, id.clone());
            id
        };
        Some(Paint { id, opacity, overprint: self.policy.overprints(c) })
    }
    pub fn xml(&self) -> String {
        let mut out = part("Graphic");
        out.push_str(defaults::PROCESS_COLORS);
        for tint in [false, true] {
            for (id, s) in &self.swatches {
                if s.base.is_some() == tint {
                    s.markup(id, &mut out)
                }
            }
        }
        out.push_str(defaults::PROCESS_INKS);
        let mut inks = self.spots.values().map(|(_, i)| i).collect::<Vec<_>>();
        inks.sort_by_key(|i| kind(i) == "Transparent");
        for (i, s) in inks.into_iter().chain(&self.die).enumerate() {
            let kind = if self.die.as_ref().is_some_and(|die| std::ptr::eq(die, s)) { "Transparent" } else { kind(s) };
            let [c, m, y, k] = s.alternate;
            let density = (0.05 + c * 0.61 + m * 0.76 + y * 0.16 + k * 1.7).min(2.);
            write!(out,r#"<Ink Self="Ink/{}" Name="{}" Angle="45" ConvertToProcess="false" Frequency="70" NeutralDensity="{}" PrintInk="true" TrapOrder="{}" InkType="{}"/>"#,Attr(&s.name),Attr(&s.name),N(density),i+5,kind).expect("String writer");
        }
        out.push_str(defaults::END_GRAPHIC);
        out
    }
}
