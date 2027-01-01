//! Decode measure options onto the same paragraph style used for page flow.
use super::invalid;
use crate::{Alignment, Hyphenation, ParagraphStyle, Result, WritingMode};
use serde_json::Value;
use std::sync::Arc;

fn dimension(value: &Value, name: &str) -> Result<f64> {
    value.as_f64().filter(|n| *n > 0. && *n <= 1e6).ok_or_else(|| invalid(name))
}

pub(super) fn read(req: &Value, base: &ParagraphStyle, rules: Arc<Hyphenation>) -> Result<ParagraphStyle> {
    let opts = &req["options"];
    let mut p = base.clone();
    let font = &req["font"];
    let names = font["families"].as_array().ok_or_else(|| invalid("font.families"))?;
    let family =
        names.first().and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| invalid("font.family"))?;
    p.text.family = family.into();
    p.text.fallback = names.iter().skip(1).filter_map(Value::as_str).map(Arc::from).collect();
    p.text.weight = font["weight"].as_u64().unwrap_or(400).clamp(1, 1000) as u16;
    p.text.bold_weight = font["boldWeight"].as_u64().unwrap_or(700).clamp(1, 1000) as u16;
    p.text.italic = font["italic"] == true;
    p.text.size = dimension(&font["px"], "font.px")?;
    p.text.leading = dimension(&req["lineHeight"], "lineHeight")?;
    p.text.tracking = opts["letterSpacingPx"].as_f64().unwrap_or_default();
    p.text.word_spacing = opts["wordSpacingPx"].as_f64().unwrap_or_default();
    p.text.language = req["language"].as_str().unwrap_or("en").into();
    p.text.host_shaping = req["hostShaping"].as_bool().unwrap_or(req.get("language").is_none());
    p.text.italic_color = p.text.color;
    p.text.bold_color = p.text.color;
    p.text.reference_color = p.text.color;
    // The supplied label carries its own weight, slant and script.
    p.references = (false, false);
    p.note_inline = true;
    p.note_marker = None;
    p.dictionary = req["dictionary"].as_str().unwrap_or("en-us").into();
    p.rules = rules;
    p.script_context = req["scriptContext"] != false;
    p.rtl = opts["direction"] == "rtl";
    p.writing = match opts["writingMode"].as_str() {
        Some("vertical-rl") => WritingMode::VerticalRl,
        Some("vertical-lr") => WritingMode::VerticalLr,
        _ => WritingMode::Horizontal,
    };
    p.cjk = cells(req, opts)?;
    if matches!(p.cjk["language"].as_str().or(p.cjk["lang"].as_str()), Some("zh" | "ja")) {
        p.fallback_script = Some(*b"Hani");
    }
    p.align = match opts["textAlign"].as_str() {
        Some("justify") => Alignment::Justify,
        Some("center") => Alignment::Center,
        Some("right") => Alignment::Right,
        Some("start") => Alignment::Start,
        Some("end") => Alignment::End,
        _ => Alignment::Left,
    };
    let ragged = p.align != Alignment::Justify;
    p.dpi = 96.;
    p.inset = 0.;
    p.end_inset = None;
    p.first_indent = 0.;
    p.indent = opts["labelColumnPx"].as_f64().unwrap_or_default();
    p.tabs = options_tabs(&opts["tabs"]);
    let stacks = &opts["stacks"];
    if stacks.is_object() {
        p.stacks = super::super::stacks::Stacks::read(&serde_json::json!({
            "stacks":"avoid","stackMinCharacters":stacks["minChars"],"stackPenalty":stacks["demerits"]
        }));
    }
    let costs = &opts["spaceBreaks"];
    if costs.is_object() {
        let cost = |key: &str| costs[key].as_f64().unwrap_or_default();
        p.spaces = super::super::spaces::Costs::read(&serde_json::json!({
            "citationBreaks":"avoid","citationBreakPenalty":cost("citations"),
            "operatorBreaks":"avoid","operatorBreakPenalty":cost("operators"),
            "wordTies":"avoid","wordTiePenalty":cost("ties"),"wordTieLanguage":costs["tieLanguage"]
        }));
    }
    p.before = 0.;
    p.after = 0.;
    p.snap = false;
    p.tighten = None;
    p.fill = None;
    p.optimal = opts["optimal"] == true && (!ragged || opts["optimalRagged"] == true);
    p.min_space = if ragged { 1. } else { opts["minShrinkRatio"].as_f64().unwrap_or(0.8) };
    p.max_space = if ragged { 1. } else { opts["maxStretchRatio"].as_f64().unwrap_or(1.5) };
    p.justify_tracking = opts["justifyTrackingPx"].as_f64().unwrap_or_default();
    p.justify_breaks = opts["justifyForcedBreaks"] == true;
    p.hyphenate = opts["hyphenate"] == true && req.get("dictionary").is_none_or(|d| !d.is_null());
    p.compounds = opts["hyphenateCompounds"] != false;
    p.hard_hyphen = ragged || opts["breakAfterHyphens"] == true || (p.hyphenate && !p.compounds);
    p.repeat_hyphen = opts["repeatHyphen"] == true;
    p.dashes = opts["breakAfterDashes"] == true;
    p.slashes = req["slashBreaks"] == true;
    p.zone = opts["hyphenationZonePx"].as_f64().filter(|_| p.hyphenate && (ragged || !p.optimal));
    p.runt = (
        opts["runtPenalty"].as_f64().unwrap_or_default(),
        opts["runtMinCharacters"].as_f64().unwrap_or_default(),
        opts["runtGraded"] == true,
    );
    p.hyphen_cost = opts["extraHyphenPenalty"].as_f64().unwrap_or_default();
    p.last_word_cost = opts["lastWordDemerits"].as_f64().unwrap_or_default();
    p.ladder = (
        opts["ladders"]["maxRun"].as_u64().unwrap_or_default().min(u32::MAX.into()) as u32,
        opts["ladders"]["demerits"].as_f64().unwrap_or_default(),
    );
    p.kashida = opts.get("kashida").and_then(|k| {
        Some((
            match k["patterns"].as_str()? {
                "nastaliq" => 2,
                "simple" => 1,
                _ => 0,
            },
            u32::try_from(k["perWord"].as_u64()?).ok()?,
            k["maxLengthPx"].as_f64()?,
        ))
    });
    Ok(p)
}

/// The public measurement shorthand uses an em/px union. Convert it
/// to the same dimensional value that the book styles already contain.
fn cells(req: &Value, opts: &Value) -> Result<Arc<Value>> {
    use serde_json::json;
    let mut cjk = opts.get("cjkComposition").cloned().unwrap_or_else(|| {
        json!({
            "punctuationWidth":"fullwidth","compressAdjacent":false,"trimLineStart":false,
            "latinSpacing":{"em":0}
        })
    });
    if !cjk.is_object() {
        return Err(invalid("cjkComposition"));
    }
    for unit in ["px", "em"] {
        if let Some(value) = cjk["latinSpacing"][unit].as_f64() {
            cjk["latinSpacing"] = json!({"unit":unit,"value":value});
            break;
        }
    }
    if cjk["gridFullLines"] == true {
        cjk["grid"] = json!({"enabled":true,"fullLines":true});
    }
    if cjk["circledNumbers"] == "western" {
        cjk["enclosedAsCjk"] = false.into();
    }
    if let Some(level) = opts.get("cjkLineBreak") {
        cjk["lineBreak"] = level.clone();
    }
    if let Some(rule) = opts.get("cjkWordBreak") {
        cjk["wordBreak"] = rule.clone();
        cjk["keepAll"] = (rule == "keep-all").into();
    }
    if let Some(n) = req.get("uprightDigits") {
        cjk["uprightDigits"] = n.clone();
    }
    if let Some(region) = req.get("region").filter(|v| v.is_string()) {
        // A caller can set the vertical writing context independently
        // of a paragraph's punctuation policy.
        cjk["verticalRegion"] = region.clone();
        if cjk.get("region").is_none() {
            cjk["region"] = region.clone();
        }
    }
    Ok(Arc::new(cjk))
}

/// Tab stops arrive in the line's coordinate space. Preserve percentage
/// positions until the line measure (including indents) is available.
fn options_tabs(settings: &Value) -> Option<Arc<crate::style::TabSettings>> {
    use crate::style::{TabLength, TabSettings, TabStop};
    let raw = settings["stops"].as_array()?;
    let stops = raw.iter().filter_map(|s| TabStop::inline(&tab_attrs(s), 96.)).collect();
    let interval = settings["intervalPx"].as_f64().filter(|n| *n > 0.).map(TabLength::Pixels);
    Some(Arc::new(TabSettings { stops, interval }))
}

pub(super) fn tab_attrs(stop: &Value) -> crate::markup::Attributes {
    let mut attrs = crate::markup::Attributes::new();
    if let Some(position) = stop["at"].as_f64() {
        attrs.insert("at".into(), format!("{position}px"));
    } else if let Some(percent) = stop["at"]["percent"].as_f64() {
        attrs.insert("at".into(), format!("{percent}%"));
    } else if stop["at"] == "end" {
        attrs.insert("at".into(), "end".into());
    }
    if let Some(gap) = stop["gapPx"].as_f64() {
        attrs.insert("gap".into(), format!("{gap}px"));
    }
    for (field, key) in [("leader", "leader"), ("align", "align"), ("decimalChar", "decimal")] {
        if let Some(v) = stop[field].as_str() {
            attrs.insert(key.into(), v.into());
        }
    }
    attrs
}

pub(super) fn variants(font: &Value) -> Result<Option<Arc<[Option<super::super::faces::Variant>; 4]>>> {
    use super::super::faces::Variant;
    let Some(list) = font["variants"].as_array() else { return Ok(None) };
    if list.len() != 3 {
        return Err(invalid("font.variants"));
    }
    let mut result = std::array::from_fn(|_| None);
    for (i, spec) in list.iter().enumerate() {
        if spec.is_null() {
            continue;
        }
        let names = spec["families"].as_array().ok_or_else(|| invalid("font.variants.families"))?;
        let family = names
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("font.variants.family"))?;
        result[i + 1] = Some(Variant {
            family: family.into(),
            fallback: names.iter().skip(1).filter_map(Value::as_str).map(Arc::from).collect(),
            weight: spec["weight"].as_u64().unwrap_or(400).clamp(1, 1000) as u16,
            italic: spec["italic"] == true,
            px: dimension(&spec["px"], "font.variants.px")?,
        });
    }
    Ok(Some(Arc::new(result)))
}
