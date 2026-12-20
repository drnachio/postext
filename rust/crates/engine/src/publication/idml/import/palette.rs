//! Convert original process channels and spot alternates separately
//! from the display preview. A tinted use does not acquire a palette ID.
use super::super::resources::{ColorKind, Paint, ResolvedColor, Resources, SpecialColor, process};
use super::{
    Reporter, Result,
    Severity::*,
    Value,
    editions::{Ids, slug},
    json,
    setup::rounded,
};
use indexmap::IndexMap;
use std::collections::HashSet;

pub(super) fn black() -> Value {
    json!({"hex":"#000000","model":"hex"})
}

fn alternate(hex: &str, tint: f64) -> [f64; 4] {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or_default();
    let full = |v: u32| 255. * (1. - (1. - f64::from(v & 255) / 255.) / tint.max(1e-6));
    process([full(rgb >> 16), full(rgb >> 8), full(rgb)])
}
fn inks(inks: [f64; 4], tint: f64) -> Value {
    let [c, m, y, k] = inks.map(|v| rounded(v * tint, 100.));
    json!({"c":c,"m":m,"y":y,"k":k})
}
fn value(color: &ResolvedColor) -> Value {
    if let Some(spot) = color.spot.as_ref().filter(|s| !s.is_empty()) {
        let full = color.cmyk.unwrap_or_else(|| alternate(&color.hex, color.tint));
        let mut v = json!({"hex":color.hex,"model":"spot","spot":{"name":spot,"cmyk":inks(full,1.)}});
        if color.tint < 1. {
            v["spot"]["tint"] = rounded(color.tint * 100., 100.).into()
        }
        v
    } else if let Some(cmyk) = color.cmyk {
        json!({"hex":color.hex,"model":"cmyk","cmyk":inks(cmyk,color.tint)})
    } else {
        json!({"hex":color.hex,"model":"hex"})
    }
}

pub(super) struct Palette<'a> {
    source: &'a Resources,
    ids: Ids,
    entries: IndexMap<String, Value>,
    pub skipped: HashSet<String>,
}
impl<'a> Palette<'a> {
    pub fn new(source: &'a Resources) -> Self {
        Self { source, ids: Ids::default(), entries: IndexMap::new(), skipped: HashSet::new() }
    }
    pub fn color(
        &mut self,
        rep: &mut Reporter,
        key: Option<&str>,
        tint: Option<f64>,
        place: Option<&str>,
    ) -> Result<Option<Value>> {
        let Some(key) = key.filter(|s| !self.source.is_no_color(s)) else { return Ok(None) };
        let Some(swatch) = self.source.swatches.get(key) else {
            let name = key
                .split_once('/')
                .filter(|(k, _)| !k.is_empty() && k.bytes().all(|c| c.is_ascii_alphabetic()))
                .map_or(key, |v| v.1);
            rep.add(
                "missingSwatch",
                Warning,
                "A colour names a swatch the document does not hold; black is used",
                Some(name),
            );
            return Ok(Some(black()));
        };
        let Some(c) = self.source.resolve_color(key, tint)? else {
            rep.add(
                "unreadableSwatch",
                Warning,
                "A swatch has values the importer cannot turn into a colour; black is used",
                Some(&swatch.name),
            );
            return Ok(Some(black()));
        };
        let label = |location: Option<&str>| match location.filter(|s| !s.is_empty()) {
            Some(s) => format!("{} ({s})", swatch.name),
            None => swatch.name.clone(),
        };
        match c.kind {
            ColorKind::Gradient => rep.add(
                "gradient",
                Warning,
                "A gradient is set as its first colour: Postext has no gradient fill",
                Some(&label(place)),
            ),
            ColorKind::MixedInk => {
                if let Some(spots) = &c.mixed_spots {
                    rep.add("mixedInkFromInks",Warning,"A mixed ink with no process equivalent is made from its inks, added up: an approximation, and its spot inks print in process",Some(&label(Some(&spots.join(", ")))));
                } else {
                    rep.add("mixedInk", Warning, "A mixed ink is set as its process equivalent", Some(&swatch.name));
                }
            }
            _ => {}
        }
        let mut v = value(&c);
        if !tint.is_some_and(|t| (0.0..100.0).contains(&t)) {
            let entry = if let Some(e) = self.entries.get(key) {
                e
            } else {
                let name = if swatch.name.is_empty() { key } else { &swatch.name };
                let id = self.ids.take(&slug(name, "colour", false));
                if c.spot.is_some() {
                    rep.add(
                        "spotColour",
                        Info,
                        "A spot colour is kept as a spot colour of the palette: it prints on its own plate",
                        Some(name),
                    )
                }
                self.entries.entry(key.to_owned()).or_insert_with(|| json!({"id":id,"name":name,"value":v}))
            };
            v["paletteId"] = entry["id"].clone();
        }
        Ok(Some(v))
    }
    pub fn finish(mut self) -> Result<Vec<Value>> {
        for (key, s) in &self.source.swatches {
            if self.entries.contains_key(key) || self.skipped.contains(key) {
                continue;
            }
            match &s.paint {
                Paint::None | Paint::Gradient(_) => continue,
                Paint::Color(c)
                    if !c.visible || matches!(c.special, Some(SpecialColor::Reserved | SpecialColor::Registration)) =>
                {
                    continue;
                }
                _ => {}
            }
            if let Some(color) = self.source.resolve_color(key, None)? {
                let id = self.ids.take(&slug(&s.name, "colour", false));
                self.entries.insert(key.clone(), json!({"id":id,"name":s.name,"value":value(&color)}));
            }
        }
        Ok(self.entries.into_values().collect())
    }
}
