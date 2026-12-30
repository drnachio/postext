//! The print values that the settings alone do not have: an entry of the
//! palette that overprints in the colour of a part or a section, and the
//! tints that a resource takes of an ink. A print render finds the inks of a
//! colour by the hex that the page paints.
use crate::{
    Color, Snapshot,
    layout::page_palette,
    style::{self, Palette},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// `#rrggbb` in small letters, without the opacity.
fn plain(hex: &str) -> String {
    let hex = if hex.starts_with('#') { hex.into() } else { format!("#{hex}") };
    hex.chars().take(7).collect::<String>().to_ascii_lowercase()
}

/// Call `found` with every colour in some settings, in the order of writing.
fn each<'a>(v: &'a Value, found: &mut impl FnMut(&'a Value)) {
    match v {
        Value::Object(_) if v["hex"].is_string() => found(v),
        Value::Object(fields) => fields.values().for_each(|v| each(v, found)),
        Value::Array(items) => items.iter().for_each(|v| each(v, found)),
        _ => (),
    }
}

fn tint(link: &Value) -> Option<f64> {
    link["tint"].as_f64().filter(|t| *t < 100. && link["paletteId"].is_string())
}

/// A colour at a tint over the paper.
fn mixed(hex: &str, tint: f64, paper: Color) -> String {
    let Some(c) = Color::from_hex(hex) else { return hex.into() };
    let mix = |ink: u8, base: u8| {
        let (ink, base) = (f64::from(ink), f64::from(base));
        (base + (ink - base) * tint.max(0.) / 100.).round() as u8
    };
    plain(&Color::rgb(mix(c.r, paper.r), mix(c.g, paper.g), mix(c.b, paper.b)).hex())
}

/// The nearest colour that is not taken: a step in blue, green or red.
fn free(hex: &str, taken: &BTreeSet<String>) -> String {
    let Some(c) = Color::from_hex(hex) else { return hex.into() };
    let rgb = [c.r, c.g, c.b].map(i32::from);
    for step in 1..256 {
        for channel in [2, 1, 0] {
            for to in [rgb[channel] + step, rgb[channel] - step] {
                if (0..256).contains(&to) {
                    let mut next = rgb;
                    next[channel] = to;
                    let out = format!("#{:02x}{:02x}{:02x}", next[0], next[1], next[2]);
                    if !taken.contains(&out) {
                        return out;
                    }
                }
            }
        }
    }
    hex.into()
}

pub(super) fn colors(book: &Snapshot) -> Vec<super::Value> {
    let mut out: Vec<Value> = vec![];
    resources(book, &mut out);
    recoloured(book, &mut out);
    out.iter().map(super::Value::from).collect()
}

/// The tints of an ink in the resources, a cell of a table for instance.
fn resources(book: &Snapshot, out: &mut Vec<Value>) {
    let settings = &book.styles.settings;
    let entries = settings["colorPalette"].as_array().map_or(&[][..], Vec::as_slice);
    let inked = |v: &Value| matches!(v["model"].as_str(), Some("cmyk" | "spot")) || v["overprint"] == true;
    let inked: BTreeSet<_> = entries.iter().filter(|e| inked(&e["value"])).filter_map(|e| e["id"].as_str()).collect();
    if inked.is_empty() {
        return;
    }
    let palette = Palette::read(settings, &BTreeMap::new());
    for resource in book.document().resources() {
        each(resource.spec(), &mut |link| {
            if tint(link).is_some() && link["paletteId"].as_str().is_some_and(|id| inked.contains(id)) {
                let value = palette.linked(link);
                if !out.contains(&value) {
                    out.push(value);
                }
            }
        });
    }
}

/// The colours that parts, sections and composed pages give to the entries
/// that overprint, whole and at each tint of the book.
fn recoloured(book: &Snapshot, out: &mut Vec<Value>) {
    let settings = &book.styles.settings;
    let entries = settings["colorPalette"].as_array().map_or(&[][..], Vec::as_slice);
    let over: BTreeSet<_> =
        entries.iter().filter(|e| e["value"]["overprint"] == true).filter_map(|e| e["id"].as_str()).collect();
    if over.is_empty() {
        return;
    }
    let palettes: Vec<_> = book.pages().map(|p| page_palette(&book.styles, p)).collect();
    if !palettes.iter().any(|p| p.keys().any(|id| over.contains(&**id))) {
        return;
    }
    let mut taken = BTreeSet::new();
    each(settings, &mut |c| {
        if c["overprint"] != true && c["model"].is_string() {
            taken.insert(plain(c["hex"].as_str().unwrap_or_default()));
        }
    });
    let knocking = palettes.iter().flatten().filter(|(id, _)| !over.contains(&***id));
    taken.extend(knocking.map(|(_, hex)| plain(hex)));
    let mut tints: Vec<f64> = vec![];
    let mut add = |link: &Value| tints.extend(tint(link).filter(|t| !tints.contains(t)));
    each(book.document().config(), &mut add);
    book.document().resources().iter().for_each(|r| each(r.spec(), &mut add));
    let page = &settings["page"]["backgroundColor"];
    let mut moved: BTreeMap<String, String> = BTreeMap::new();
    let mut last = None;
    for palette in palettes {
        // The pages of a part have the same colours.
        if last.as_ref() == Some(&palette) {
            continue;
        }
        let mut hexes: BTreeMap<_, _> = palette.iter().map(|(id, hex)| (id.clone(), plain(hex))).collect();
        last = Some(palette);
        for id in hexes.keys().filter(|id| over.contains(&***id)).cloned().collect::<Vec<_>>() {
            let mut hex = hexes[&id].clone();
            if taken.contains(&hex) {
                let to = moved.entry(hex.clone()).or_insert_with(|| free(&hex, &taken)).clone();
                taken.insert(to.clone());
                hex = to;
                hexes.insert(id, hex.clone());
            }
            let own = page["paletteId"].as_str().and_then(|id| hexes.get(id)).and_then(|h| Color::from_hex(h));
            let paper = match (own, tint(page)) {
                (Some(c), Some(t)) => Color::from_hex(&mixed(&c.hex(), t, Color::WHITE)),
                (Some(c), None) => Some(c),
                _ => style::ground(page),
            };
            let paper = paper.unwrap_or(Color::WHITE);
            for hex in std::iter::once(hex.clone()).chain(tints.iter().map(|t| mixed(&hex, *t, paper))) {
                let value = json!({"hex":hex,"model":"hex","overprint":true});
                if !out.contains(&value) {
                    out.push(value);
                }
            }
        }
    }
}
