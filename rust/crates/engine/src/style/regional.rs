//! Apply defaults which depend on the language and the page axes
//! before constructing concrete paragraph and page styles.
use crate::{
    Error, Result,
    language::tag::{Parts, normalized, parts, undivided},
    merge_config,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn present(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}
fn cjk_defaults(tag: &Parts<'_>, authored: &Value, full: &mut Value) -> &'static str {
    let authored = &*super::annotations::known(authored, full);
    let named = authored["region"].as_str().filter(|v| matches!(*v, "mainland" | "hongkong" | "taiwan" | "japan"));
    let area = match named {
        Some("japan") => "japan",
        Some("hongkong") => "hongkong",
        Some("taiwan") => "taiwan",
        Some(_) => "mainland",
        None => match (tag.language, tag.region) {
            ("ja", _) => "japan",
            ("zh", "cn" | "sg" | "my") => "mainland",
            ("zh", "hk" | "mo") => "hongkong",
            ("zh", "tw") => "taiwan",
            ("zh", _) if tag.script == "hant" => "taiwan",
            ("ko", _) => "korea",
            _ => "mainland",
        },
    };
    if area != "mainland" {
        static REGIONS: OnceLock<Value> = OnceLock::new();
        let data = REGIONS
            .get_or_init(|| serde_json::from_str(include_str!("../../data/cjk.json")).expect("CJK regional settings"));
        for (key, value) in data[area].as_object().unwrap() {
            if authored[key].is_null() {
                full[key] = value.clone();
            } else if value.is_object() && authored[key].is_object() {
                full[key] = merge_config(value, &authored[key]);
            }
        }
    }
    if named.is_none() && !authored["region"].is_null() {
        full["region"] = if area == "korea" { "mainland" } else { area }.into();
    }
    // The configuration accepts 0 (off) or a two-, three- or
    // four-digit limit. In particular 1 falls back to 2, just as
    // in the original resolver, for both body text and notes.
    if !authored["uprightDigits"].is_null() {
        let v = &authored["uprightDigits"];
        let requested = v.as_f64().or_else(|| {
            let raw = v.as_str()?.trim();
            if raw.is_empty() { Some(0.) } else { raw.parse().ok() }
        });
        let digits = match requested {
            Some(0.) => 0,
            Some(3.) => 3,
            Some(4.) => 4,
            _ => 2,
        };
        full["uprightDigits"] = digits.into();
    }
    // Language sets the emphasis and word break policy independently
    // of a named punctuation region.
    if !matches!(authored["emphasis"].as_str(), Some("italic" | "dots")) {
        let dots = matches!(tag.language, "zh" | "ja");
        if dots || area != "mainland" || authored["emphasis"].is_string() {
            full["emphasis"] = if dots { "dots" } else { "italic" }.into();
        }
    }
    let keep = match authored["wordBreak"].as_str() {
        Some("normal") => false,
        Some("keep-all") => true,
        _ => tag.language == "ko",
    };
    if keep {
        full["wordBreak"] = "keep-all".into();
    } else if let Some(fields) = full.as_object_mut() {
        fields.shift_remove("wordBreak");
    }
    area
}

/// The settings of Chinese, Japanese and Korean text as the paragraphs read
/// them.
pub(super) fn composition(cjk: &Value, dpi: f64) -> Value {
    let mut out = cjk.clone();
    if !out.is_object() {
        return out;
    }
    if out["circledNumbers"] == "western" {
        out["enclosedAsCjk"] = false.into();
    }
    if out["composeDesignText"] == false {
        out["plainDesignText"] = true.into();
    }
    // The space beside letters grows with the text or is a length.
    let space = &cjk["latinSpacing"];
    if !matches!(space["unit"].as_str(), Some("em" | "px")) {
        out["latinSpacing"] = match (space["unit"].as_str(), space["value"].as_f64()) {
            (Some("rem"), Some(n)) => serde_json::json!({"value":n.max(0.),"unit":"em"}),
            (Some(_), Some(_)) => serde_json::json!({"value":super::dim(space, dpi, 0., 0.).max(0.),"unit":"px"}),
            _ => serde_json::json!({"value":0.25,"unit":"em"}),
        };
    }
    out
}

fn placement(config: &Value) -> Option<&str> {
    config["footnotes"]["placement"].as_str().filter(|v| matches!(*v, "column" | "chapterEnd" | "spread"))
}

/// Notes of the Russian tradition count by page, open with an indent and
/// use asterisks. Bulgarian, Macedonian and Serbian books do not.
fn russian(tag: &Parts<'_>) -> bool {
    tag.script == "cyrl" && !matches!(tag.language, "bg" | "mk" | "sr" | "sh" | "bs" | "cnr" | "hr")
}

/// How the notes are counted when the document does not say, for the
/// languages that have a custom of their own.
pub(super) fn note_numbering(config: &Value, locale: &str) -> Option<&'static str> {
    let normalized = normalized(locale);
    let tag = parts(&normalized);
    let vertical = config["layout"]["writingMode"] == "vertical-rl";
    let place = placement(config);
    let spread = if vertical { "spread" } else { "page" };
    if russian(&tag) {
        return match place {
            None | Some("column") => Some("page"),
            Some("spread") => Some(spread),
            _ => None,
        };
    }
    (tag.language == "ja").then_some(match place {
        Some("spread") => spread,
        _ if vertical => "chapter",
        _ => "page",
    })
}

/// The settings of the notes that depend on the language and were left out.
fn notes(tag: &Parts<'_>, config: &Value, full: &mut Value, vertical: bool) {
    let authored = &config["footnotes"];
    // The size left out depends on the position of the call.
    if !authored["markerSize"].is_object() {
        full["footnotes"]["markerSize"] = Value::Null;
    }
    let mut set = |key: &str, value: Value| {
        if authored[key].is_null() {
            full["footnotes"][key] = value;
        }
    };
    if russian(tag) {
        set("firstLineIndent", serde_json::json!({"value":1.5,"unit":"em"}));
        set("symbols", serde_json::json!(["*"]));
    } else if tag.language == "ja" {
        let place = placement(config).unwrap_or(if vertical { "chapterEnd" } else { "column" });
        set("placement", place.into());
        if vertical {
            set("markerPosition", "right".into());
            set("markerTemplate", "（{n}）".into());
        }
        if place == "chapterEnd" {
            set("numberGap", "em".into());
            set("hangingIndent", serde_json::json!({"value":2,"unit":"em"}));
        }
        if authored["separator"]["width"].is_null() {
            full["footnotes"]["separator"]["width"] = (1. / 3.).into();
        }
    }
    // Any other word says nothing of where the number goes.
    if !matches!(authored["noteNumberPosition"].as_str(), Some("superscript" | "inline"))
        && let Some(notes) = full["footnotes"].as_object_mut()
    {
        notes.shift_remove("noteNumberPosition");
    }
    let position = authored["markerPosition"].as_str();
    if !position.is_some_and(|v| matches!(v, "superscript" | "inline" | "side" | "right")) {
        let own = tag.language == "ja" && vertical;
        let format = authored["numberFormat"].as_str().and_then(|v| crate::parse_number_format(v, "en"));
        let circled = format == Some("circled-decimal");
        full["footnotes"]["markerPosition"] = match (own, circled) {
            (true, _) => "right",
            (false, true) => "inline",
            _ => "superscript",
        }
        .into();
    }
}

/// The language the text of these settings is in.
pub(crate) fn text_locale<'a>(config: &'a Value, fallback: &'a str) -> &'a str {
    let hyphen = &config["bodyText"]["hyphenation"];
    present(&config["locale"])
        .or_else(|| present(&hyphen["tag"]))
        .or_else(|| present(&hyphen["locale"]))
        .unwrap_or(fallback)
}

/// A section that is not a group of settings. The page, its text and its
/// titles must be one. Any other keeps its default, as an unknown value does.
pub(super) fn sections(full: &mut Value) -> Result<()> {
    for section in ["page", "bodyText", "headings", "cjk"] {
        if !full[section].is_object() && !full[section].is_null() {
            return Err(Error::Configuration(format!("expected {section} settings")));
        }
    }
    let restore = |own: &mut Value, defaults: &Value| {
        for (key, value) in defaults.as_object().into_iter().flatten() {
            if value.is_object() && !own[key].is_object() && !own[key].is_null() {
                own[key] = value.clone();
            }
        }
    };
    restore(full, super::defaults());
    let hyphenation = json!({"hyphenation":super::defaults()["bodyText"]["hyphenation"]});
    restore(&mut full["bodyText"], &hyphenation);
    // So does a break written as a word, such as `"breakBefore": "page"`. In
    // a named style of titles it leaves the break of the level.
    let breaks = |own: &Value| json!({"breakBefore":own["breakBefore"],"breakAfter":own["breakAfter"]});
    if full["parts"].is_object() {
        restore(&mut full["parts"], &breaks(&super::defaults()["parts"]));
    }
    for level in full["headings"]["levels"].as_array_mut().into_iter().flatten() {
        let of = super::array(&super::defaults()["headings"]["levels"]).iter().find(|l| l["level"] == level["level"]);
        if let (Some(of), true) = (of, level.is_object()) {
            restore(level, &breaks(of));
        }
    }
    for style in full["headingStyles"].as_array_mut().into_iter().flatten() {
        if !style["breakBefore"].is_object()
            && let Some(own) = style.as_object_mut()
        {
            own.shift_remove("breakBefore");
        }
    }
    Ok(())
}

pub(super) fn resolve<'a>(full: &mut Value, config: &'a Value, fallback: &'a str) -> Result<&'a str> {
    let hyphen = &config["bodyText"]["hyphenation"];
    let locale = text_locale(config, fallback);
    let requested = present(&hyphen["tag"]).or_else(|| present(&hyphen["locale"])).unwrap_or(locale);
    let written = hyphen["enabled"].as_bool();
    if undivided(requested) || written.is_none() && present(&config["locale"]).is_some_and(undivided) {
        full["bodyText"]["hyphenation"]["enabled"] = false.into();
    }
    let normalized = normalized(locale);
    let tag = parts(&normalized);
    if tag.script == "arab"
        && config["bodyText"]["blockquote"]["italic"].as_bool().is_none()
        && let Some(quote) = full["bodyText"]["blockquote"].as_object_mut()
    {
        quote.insert("italic".into(), false.into());
    }
    if tag.language == "ja" {
        for (key, fallback) in [("labelNumberGap", ""), ("labelSeparator", "\u{3000}")] {
            if config["captionStyle"][key].is_null() {
                full["captionStyle"][key] = fallback.into();
            }
        }
    }
    let rtl = match config["direction"].as_str() {
        Some("rtl") => true,
        Some("ltr") => false,
        _ => tag.rtl(),
    };
    if rtl {
        full["direction"] = "rtl".into();
    } else {
        full.as_object_mut().unwrap().shift_remove("direction");
    }
    let vertical = config["layout"]["writingMode"] == "vertical-rl";
    let comic = &config["comics"];
    let reverse = comic.is_object()
        && match comic["readingDirection"].as_str() {
            Some("ltr") => false,
            Some("rtl") => true,
            _ => {
                tag.language == "ja" || (tag.language == "zh" && tag.script == "hant") || comic["artDirection"] == "rtl"
            }
        };
    if !matches!(config["page"]["binding"].as_str(), Some("left" | "right")) {
        full["page"]["binding"] = if vertical || rtl || reverse { "right" } else { "left" }.into();
    }
    notes(&tag, config, full, vertical);
    let region = cjk_defaults(&tag, &config["cjk"], &mut full["cjk"]);
    let grid = config["cjk"]["grid"]["enabled"] == true;
    if (vertical || grid) && config["headings"]["balancing"]["enabled"].is_null() {
        if !full["headings"]["balancing"].is_object() && !full["headings"]["balancing"].is_null() {
            return Err(Error::Configuration("expected heading balancing settings".into()));
        }
        full["headings"]["balancing"]["enabled"] = false.into();
    }
    if grid {
        if config["bodyText"]["avoidWidows"].is_null() {
            full["bodyText"]["avoidWidows"] = false.into();
        }
        if region == "japan" && config["bodyText"]["avoidOrphans"].is_null() {
            full["bodyText"]["avoidOrphans"] = false.into();
        }
    }
    Ok(locale)
}
