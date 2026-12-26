//! Convert the nine built-in project styles and named overrides to
//! typed, absolute lettering styles at one document scale.
use super::ids;
use crate::{
    Error, Result,
    comics::{
        Placement,
        lettering::{BodyKind, Dash, Outline, Style, TailKind, TailStyle},
    },
    language::tag::Parts,
    style::pixels,
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

pub(super) const ROLES: [&str; 9] =
    ["speech", "thought", "whisper", "shout", "radio", "caption", "inner", "note", "sfx"];

fn families(tag: &Parts<'_>) -> (&'static str, &'static str) {
    match (tag.language, tag.script) {
        ("ja", _) => ("Zen Antique", "Dela Gothic One"),
        ("zh", "hant") => ("LXGW WenKai TC", "LXGW WenKai TC"),
        ("zh", _) => ("Noto Sans SC", "ZCOOL KuaiLe"),
        (_, "arab") => ("Playpen Sans Arabic", "Lalezar"),
        (_, "grek" | "cyrl") => ("Comic Relief", "Dela Gothic One"),
        _ => ("Comic Neue", "Bangers"),
    }
}

fn shape(value: &Value, role: &str) -> BodyKind {
    match value.as_str() {
        Some("oval") => BodyKind::Oval,
        Some("wavy") => BodyKind::Wavy,
        Some("cloud") => BodyKind::Cloud,
        Some("rounded") => BodyKind::Rounded,
        Some("rectangle") => BodyKind::Rectangle,
        Some("burst") => BodyKind::Burst,
        Some("electric") => BodyKind::Electric,
        Some("none") => BodyKind::None,
        _ => match role {
            "thought" => BodyKind::Cloud,
            "shout" => BodyKind::Burst,
            "radio" => BodyKind::Electric,
            "caption" | "note" => BodyKind::Rectangle,
            "inner" => BodyKind::Rounded,
            "sfx" => BodyKind::None,
            _ => BodyKind::Oval,
        },
    }
}

fn tail(value: &Value, role: &str) -> TailKind {
    match value.as_str() {
        Some("curved") => TailKind::Curved,
        Some("wedge") => TailKind::Wedge,
        Some("bubbles") => TailKind::Bubbles,
        Some("zigzag") => TailKind::Zigzag,
        Some("none") => TailKind::None,
        _ => match role {
            "thought" => TailKind::Bubbles,
            "shout" => TailKind::Wedge,
            "radio" => TailKind::Zigzag,
            "caption" | "note" | "inner" | "sfx" => TailKind::None,
            _ => TailKind::Curved,
        },
    }
}

fn position(s: Option<&str>, id: &str) -> Option<Placement> {
    let pos = match s {
        Some("auto") => None,
        Some(v) => {
            ["top-start", "bottom-start", "top-end", "bottom-end", "top", "bottom"].into_iter().find(|&x| x == v)
        }
        None => None,
    };
    if pos.is_some() || s == Some("auto") {
        return pos.map(Placement::Keyword);
    }
    match id {
        "caption" => Some(Placement::Keyword("top-start")),
        "note" => Some(Placement::Keyword("bottom-end")),
        _ => None,
    }
}

struct Book<'a> {
    cfg: &'a Value,
    dpi: f64,
    em: f64,
    display: &'static str,
    family: Arc<str>,
    allow_italic: bool,
    leading: f64,
    column: usize,
}

impl Book<'_> {
    fn style(&self, id: &str, v: &Value) -> Result<Style> {
        let book = self.cfg;
        let scale = v["fontScale"].as_f64().unwrap_or(match id {
            "shout" => 1.15,
            "whisper" => 0.9,
            "note" => 0.8,
            "sfx" => 2.4,
            _ => 1.,
        });
        let size = self.em * if scale > 0. { scale } else { 1. };
        if !(size * self.leading).is_finite() || size > 1e8 || size <= 0. {
            return Err(Error::Layout("invalid balloon type size".into()));
        }
        let length = |v: &Value, default: f64| if v.is_null() { Ok(default) } else { pixels(v, self.dpi, size) };
        // A thickness below zero is none.
        let room = |v: &Value, default: f64| length(v, default).map(|n| n.max(0.));
        let pt = |n: f64| n / 72. * self.dpi;
        let sfx = id == "sfx";
        let family = v["fontFamily"].as_str().or_else(|| sfx.then_some(self.display));
        let bold = v["bold"].as_bool().unwrap_or_else(|| match id {
            "sfx" => !matches!(family.map(str::trim), Some("Bangers" | "Dela Gothic One" | "ZCOOL KuaiLe" | "Lalezar")),
            "shout" => true,
            _ => book["bold"] == true,
        });
        let italic = self.allow_italic && v["italic"].as_bool().unwrap_or(id == "inner" || book["italic"] == true);
        let transform = match v["textTransform"].as_str() {
            Some("uppercase") => true,
            Some("none") => false,
            _ => book["textTransform"] == "uppercase",
        };
        let tracking = if v["letterSpacing"].is_null() { &book["letterSpacing"] } else { &v["letterSpacing"] };
        let halo = sfx || !v["halo"].is_null();
        let value = |key: &str, fallback: f64| v[key].as_f64().unwrap_or(fallback);
        let explicit = |n: f64| (n != 0.).then_some(n);
        let mut style = Style {
            id: id.into(),
            outline: Outline {
                shape: shape(&v["shape"], id),
                padding: room(&v["padding"], size * 0.55)?,
                roundness: Some(value("roundness", 2.2)).filter(|&n| n > 0.),
                wobble: value("wobble", 0.),
                halo: room(&v["halo"], if sfx { pt(1.5) } else { 0. })?,
                burst_points: explicit(value("burstPoints", 14.)),
                burst_depth_ratio: explicit(value("burstDepth", 0.22)),
                ..Default::default()
            },
            fill: v["fill"]["hex"]
                .as_str()
                .unwrap_or(match id {
                    "caption" => "#fff4c2",
                    "inner" => "#f2f2f2",
                    _ => "#ffffff",
                })
                .into(),
            stroke: v["stroke"]["hex"].as_str().unwrap_or("#000000").into(),
            stroke_width: room(
                &v["strokeWidth"],
                pt(match id {
                    "sfx" => 0.,
                    "shout" => 0.8,
                    _ => 0.6,
                }),
            )?,
            dash: v["dash"].as_bool().unwrap_or(id == "whisper").then_some(Dash::Standard),
            double: v["double"] == true,
            double_gap: None,
            aspect: Some(value(
                "aspect",
                match id {
                    "inner" | "caption" => 3.,
                    "note" => 4.,
                    _ => 1.6,
                },
            )),
            tail: TailStyle {
                kind: tail(&v["tail"], id),
                width: room(&v["tailWidth"], size * 0.9)?,
                reach: Some(value("tailReach", 0.55)),
                gap: None,
            },
            head: match v["target"].as_str() {
                Some("mouth") => false,
                Some("head") => true,
                _ => id == "thought",
            },
            position: position(v["position"].as_str(), id),
            butt: v["butt"].as_bool().unwrap_or(matches!(id, "caption" | "note")),
            family: self.family.clone(),
            size,
            line_height: self.leading,
            weight: if bold { 700 } else { 400 },
            italic: italic.then_some(true),
            color: v["color"]["hex"].as_str().or_else(|| book["color"]["hex"].as_str()).unwrap_or("#000000").into(),
            uppercase: transform,
            letter_spacing: length(tracking, 0.)?,
            align_start: match v["align"].as_str() {
                Some("start") => true,
                Some("center") => false,
                _ => matches!(id, "caption" | "inner" | "note"),
            },
            preserve_emphasis: false,
            hyphenate: false,
            writing: None,
            max_column_chars: self.column,
            drop_final_stop: book["dropFinalStop"].as_bool(),
            double_dash: book["doubleDash"] == true,
            halo_color: halo.then(|| v["haloColor"]["hex"].as_str().unwrap_or("#ffffff").into()),
            rotate: value("rotate", 0.),
            skew: value("skew", 0.),
        };
        if let Some(f) = family.filter(|s| !s.is_empty()) {
            style.family = f.into()
        }
        Ok(style)
    }
}

pub(super) fn styles(c: &Value, tag: Parts<'_>, vertical: bool, em: f64, dpi: f64) -> Result<Vec<Style>> {
    let cfg = &c["lettering"];
    let (body, display) = families(&tag);
    let cjk = matches!(tag.language, "ja" | "ko" | "zh");
    let rtl = tag.rtl();
    let leading = cfg["lineHeight"].as_f64().filter(|v| *v > 0. && *v != 1.15).unwrap_or(if cjk || vertical {
        1.5
    } else if rtl {
        1.45
    } else {
        1.15
    });
    let column = cfg["maxColumnChars"].as_f64().filter(|n| *n >= 1.).unwrap_or(8.).round();
    if column > u32::MAX as f64 {
        return Err(Error::Limit("lettering column length"));
    }
    let book = Book {
        cfg,
        dpi,
        em,
        display,
        family: cfg["fontFamily"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(body).into(),
        allow_italic: !cjk && !rtl,
        leading,
        column: column as usize,
    };
    let mut defs = BTreeMap::new();
    let mut keys = ROLES.to_vec();
    for (id, entry) in ids(&c["balloonStyles"]) {
        if let std::collections::btree_map::Entry::Vacant(slot) = defs.entry(id) {
            slot.insert(entry);
            if !ROLES.contains(&id) {
                keys.push(id)
            }
        }
    }
    keys.into_iter().map(|id| book.style(id, defs.get(id).copied().unwrap_or(&Value::Null))).collect()
}
