//! Colours linked to an entry of the palette. They keep the name of the
//! entry and the colour it had when they were written, so the settings are
//! read through the palette before anything else is.
use super::array;
use crate::Color;
use serde_json::{Map, Value};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

/// The entries in force, and the paper that a tint of one lets through.
#[derive(Clone, Default)]
pub(crate) struct Palette {
    entries: BTreeMap<Arc<str>, Value>,
    paper: Option<(Color, Option<[f64; 4]>)>,
}

const INKS: [&str; 4] = ["c", "m", "y", "k"];

fn inks(v: &Value) -> Option<[f64; 4]> {
    (v["model"] == "cmyk" && v["cmyk"].is_object()).then(|| INKS.map(|k| v["cmyk"][k].as_f64().unwrap_or(0.)))
}
fn cents(v: f64) -> f64 {
    (v * 100.).round() / 100.
}

/// The page under a tint. A page without a colour of its own is white.
pub(crate) fn ground(page: &Value) -> Option<Color> {
    let hex = page["hex"].as_str()?;
    let digits = hex.trim_start_matches('#').as_bytes();
    let six = digits.get(..6).is_some_and(|d| d.iter().all(u8::is_ascii_hexdigit));
    Color::from_hex(hex).filter(|_| six)
}

impl Palette {
    /// The palette of some settings, with the colours that a part, a section
    /// or a page gives to its entries.
    pub fn read(config: &Value, own: &BTreeMap<Arc<str>, Arc<str>>) -> Self {
        let mut entries = BTreeMap::new();
        for entry in array(&config["colorPalette"]) {
            if let Some(id) = entry["id"].as_str()
                && entry["value"]["hex"].is_string()
            {
                entries.insert(id.into(), entry["value"].clone());
            }
        }
        for (id, hex) in own {
            entries.insert(id.clone(), serde_json::json!({"hex":&**hex,"model":"hex"}));
        }
        let page = &config["page"]["backgroundColor"];
        let paper = ground(page).map(|c| (c, inks(page)));
        Self { entries, paper }
    }

    /// A linked colour as its entry gives it.
    pub fn linked(&self, link: &Value) -> Value {
        link.as_object().and_then(|l| self.value(l)).map_or_else(|| link.clone(), Value::Object)
    }

    /// What a linked colour becomes, if it changes.
    fn value(&self, link: &Map<String, Value>) -> Option<Map<String, Value>> {
        let entry = self.entries.get(link.get("paletteId")?.as_str()?)?;
        let mut out = link.clone();
        match link.get("tint").and_then(Value::as_f64).filter(|t| *t < 100.) {
            Some(tint) => {
                ["cmyk", "spot", "overprint"].iter().for_each(|k| drop(out.shift_remove(*k)));
                self.tinted(entry, tint.max(0.) / 100., &mut out);
            }
            None => {
                out["hex"] = entry["hex"].clone();
                if entry["model"].is_string() {
                    out.insert("model".into(), entry["model"].clone());
                }
            }
        }
        (out != *link).then_some(out)
    }

    /// An entry at a strength over the page, in its own model: every ink is
    /// scaled, and a spot colour stays on its plate.
    fn tinted(&self, entry: &Value, strength: f64, out: &mut Map<String, Value>) {
        let (paper, under) = self.paper.unwrap_or((Color::WHITE, None));
        let hex = entry["hex"].as_str().unwrap_or_default();
        out["hex"] = match Color::from_hex(hex) {
            Some(c) => {
                let mix = |ink: u8, base: u8| (f64::from(base) + (f64::from(ink) - f64::from(base)) * strength).round();
                let [r, g, b] = [(c.r, paper.r), (c.g, paper.g), (c.b, paper.b)].map(|(a, b)| mix(a, b) as u8);
                Color::rgb(r, g, b).hex().into()
            }
            None => hex.into(),
        };
        let mut model = entry["model"].as_str().unwrap_or("hex");
        if let Some(own) = inks(entry) {
            let under = under.unwrap_or_default();
            let mixed = INKS.iter().enumerate().map(|(i, k)| {
                let value = cents((own[i] * strength + under[i] * (1. - strength)).min(100.));
                ((*k).into(), value.into())
            });
            out.insert("cmyk".into(), Value::Object(mixed.collect()));
        } else if model == "spot" && entry["spot"].is_object() {
            let mut spot = entry["spot"].clone();
            spot["tint"] = cents(spot["tint"].as_f64().unwrap_or(100.) * strength).into();
            out.insert("spot".into(), spot);
        } else if matches!(model, "spot" | "cmyk") {
            model = "hex";
        }
        out.insert("model".into(), model.into());
        if entry["overprint"] == true {
            out.insert("overprint".into(), true.into());
        }
    }

    // The palette itself is no link, and the settings of the HTML viewer
    // are read through their own once they are merged.
    fn fields(v: &Map<String, Value>) -> impl Iterator<Item = &Value> {
        v.iter().filter(|(k, _)| !matches!(k.as_str(), "colorPalette" | "htmlViewer")).map(|(_, v)| v)
    }
    fn is_link(v: &Map<String, Value>) -> bool {
        v.get("hex").is_some_and(Value::is_string) && v.get("paletteId").is_some_and(Value::is_string)
    }
    fn stale(&self, v: &Value) -> bool {
        match v {
            Value::Object(fields) if Self::is_link(fields) => self.value(fields).is_some(),
            Value::Object(fields) => Self::fields(fields).any(|v| self.stale(v)),
            Value::Array(items) => items.iter().any(|v| self.stale(v)),
            _ => false,
        }
    }

    /// Give every linked colour the one of its entry. It keeps the link.
    pub fn apply(&self, v: &mut Value) {
        if self.entries.is_empty() {
            return;
        }
        match v {
            Value::Object(fields) if Self::is_link(fields) => {
                if let Some(new) = self.value(fields) {
                    *fields = new;
                }
            }
            Value::Object(fields) => fields
                .iter_mut()
                .filter(|(k, _)| !matches!(k.as_str(), "colorPalette" | "htmlViewer"))
                .for_each(|(_, v)| self.apply(v)),
            Value::Array(items) => items.iter_mut().for_each(|v| self.apply(v)),
            _ => (),
        }
    }
    /// The same settings, unless a colour in them has to change.
    pub fn over<'a>(&self, v: &'a Value) -> Cow<'a, Value> {
        if self.entries.is_empty() || !self.stale(v) {
            return Cow::Borrowed(v);
        }
        let mut own = v.clone();
        self.apply(&mut own);
        Cow::Owned(own)
    }
}

/// Write the colours of a part or a section in the list of the book, for
/// what looks for one of them by its name.
pub(super) fn name(list: &mut Value, own: &BTreeMap<Arc<str>, Arc<str>>) {
    if own.is_empty() {
        return;
    }
    if !list.is_array() {
        *list = Value::Array(vec![]);
    }
    let Some(list) = list.as_array_mut() else { return };
    for (id, hex) in own {
        let value = serde_json::json!({"hex":&**hex,"model":"hex"});
        match list.iter_mut().find(|c| c["id"] == **id) {
            Some(entry) => entry["value"] = value,
            None => list.push(serde_json::json!({"id":&**id,"name":&**id,"value":value})),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(config: &Value, own: &[(&str, &str)]) -> Value {
        let own = own.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
        Palette::read(config, &own).over(config).into_owned()
    }

    #[test]
    fn a_link_takes_the_colour_of_its_entry() {
        let config = json!({
            "colorPalette":[{"id":"red","value":{"hex":"#cc0000","model":"hex"}}],
            "a":[{"color":{"hex":"#111111","model":"hex","paletteId":"red"}}],
            "b":{"hex":"#222222","model":"hex","paletteId":"gone"},
            "htmlViewer":{"c":{"hex":"#333333","paletteId":"red"}}
        });
        let out = read(&config, &[]);
        assert_eq!(out["a"][0]["color"], json!({"hex":"#cc0000","model":"hex","paletteId":"red"}));
        assert_eq!(out["b"], config["b"]);
        assert_eq!(out["htmlViewer"], config["htmlViewer"]);
        let out = read(&config, &[("red", "#00cc00"), ("gone", "#0000cc")]);
        assert_eq!((&out["a"][0]["color"]["hex"], &out["b"]["hex"]), (&json!("#00cc00"), &json!("#0000cc")));
        assert_eq!(out["colorPalette"], config["colorPalette"]);
    }

    #[test]
    fn a_tint_lets_the_page_through() {
        let link = json!({"hex":"#000000","paletteId":"ink","tint":25});
        let entry = json!({"hex":"#804000","model":"cmyk","cmyk":{"c":0,"m":50,"y":100,"k":50}});
        let mut config = json!({"colorPalette":[{"id":"ink","value":entry}],"a":link});
        let out = read(&config, &[]);
        assert_eq!(out["a"]["hex"], "#dfcfbf");
        assert_eq!(out["a"]["cmyk"], json!({"c":0.0,"m":12.5,"y":25.0,"k":12.5}));
        config["page"]["backgroundColor"] = json!({"hex":"#000000","model":"hex"});
        assert_eq!(read(&config, &[])["a"]["hex"], "#201000");
    }

    #[test]
    fn settings_that_agree_are_not_copied() {
        let config = json!({
            "colorPalette":[{"id":"red","value":{"hex":"#cc0000","model":"hex"}}],
            "a":{"hex":"#cc0000","model":"hex","paletteId":"red"}
        });
        assert!(matches!(Palette::read(&config, &BTreeMap::new()).over(&config), Cow::Borrowed(_)));
    }
}
