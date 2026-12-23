//! Apply defaults which depend on the language and the page axes
//! before constructing concrete paragraph and page styles.
use crate::{
    Error, Result,
    language::tag::{Parts, normalized, parts},
    merge_config,
};
use serde_json::Value;
use std::sync::OnceLock;

fn present(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}
fn cjk_defaults(tag: &Parts<'_>, authored: &Value, full: &mut Value) -> &'static str {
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
    if named.is_none() && matches!(area, "mainland" | "korea") && !authored["region"].is_null() {
        full["region"] = "mainland".into();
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

pub(super) fn resolve<'a>(full: &mut Value, config: &'a Value, fallback: &'a str) -> Result<&'a str> {
    for section in ["page", "bodyText", "headings", "cjk"] {
        if !full[section].is_object() && !full[section].is_null() {
            return Err(Error::Configuration(format!("expected {section} settings")));
        }
    }
    let hyphen = &config["bodyText"]["hyphenation"];
    let locale = present(&config["locale"])
        .or_else(|| present(&hyphen["tag"]))
        .or_else(|| present(&hyphen["locale"]))
        .unwrap_or(fallback);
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
