//! The words of a composed page's fit: the steps tried, the fixes proposed and the decorations met.

use serde_json::Value;

use super::{has, js, num, round, s, say, truthy};
use crate::{
    quality::FrameEdge,
    vdt::{ReflowChange, ReflowEvent},
};

/// A step the layout tried to make a frame fit. `v` is the step's name, or an object with the name in `step`
/// and where the frame's text and pictures were left in `scale` and `imageScale`.
pub(super) fn fit_step(v: &Value) -> String {
    let step = if v.is_object() { &v["step"] } else { v };
    match step.as_str() {
        Some("free") => "free space".to_owned(),
        Some("push") => "room from the frames around it (moved, or yielding with shrink)".to_owned(),
        Some("scaleImages") if has(v, "imageScale") => format!("pictures down to {}", percent(num(v, "imageScale"))),
        Some("scaleImages") => "smaller pictures".to_owned(),
        Some("redistribute") => "the other frames of its group down to their minimum".to_owned(),
        Some("shrinkText") if num(v, "scale") < 1.0 => format!("text down to {}", percent(num(v, "scale"))),
        Some("shrinkText") => "smaller text".to_owned(),
        Some("continue") => "continuing on another page (its frame there takes none of it)".to_owned(),
        _ => say(step),
    }
}

/// A fix for a frame its content overflows.
pub(super) fn overflow_proposal(v: &Value) -> String {
    match v["kind"].as_str() {
        Some("allowShrink") => {
            let word = match v["word"].as_str() {
                Some("whole") => ", where its long word is whole",
                Some("divided") => ", a long word divided",
                _ => "",
            };
            let also = if v["also"].as_array().is_some_and(|a| !a.is_empty()) { ", fit.shrinkText: true" } else { "" };
            format!("let its text shrink to {}{word} (fit.minScale: {}{also})", percent(num(v, "value")), s(v, "value"))
        }
        Some("raiseMax") => format!("raise maxHeight to {}", length(&v["value"])),
        Some("lowerMin") => format!("lower the minHeight of \"{}\" to {}", s(v, "frame"), length(&v["value"])),
        Some("continueNextPage") => "continue on the next page (overflow.continueIn: \"next-page\")".to_owned(),
        Some("useTemplate") => format!("set the page with template \"{}\"", s(v, "value")),
        Some("shortenText") => format!("cut about {} characters", s(v, "value")),
        _ => s(v, "kind"),
    }
}

/// A fix for a frame that lies under another.
pub(super) fn cover_proposal(v: &Value) -> String {
    match v["kind"].as_str() {
        Some("layer") => format!("paint the covering frame under it (layer: {})", s(v, "value")),
        Some("exclude") => "make the covering frame push its text round it (exclude: \"push\")".to_owned(),
        Some("move") => {
            let mut parts = Vec::new();
            for (key, ahead, back) in [("dxMm", "right", "left"), ("dyMm", "down", "up")] {
                let by = num(v, key);
                if by != 0.0 {
                    parts.push(format!("{} mm {}", js(by.abs()), if by > 0.0 { ahead } else { back }));
                }
            }
            let way = if parts.is_empty() { "off it".to_owned() } else { parts.join(" and ") };
            format!("move \"{}\" {way}", s(v, "frame"))
        }
        _ => s(v, "kind"),
    }
}

/// A fix for a frame that runs out of its area.
pub(super) fn outside_proposal(v: &Value) -> String {
    match v["kind"].as_str() {
        Some("maxHeight") => format!("hold it to maxHeight {}", length(&v["value"])),
        Some("minHeight") => format!("raise the minHeight of \"{}\" to {}", s(v, "frame"), length(&v["value"])),
        Some("continueNextPage") => {
            "let the rest continue on the next page (overflow.continueIn: \"next-page\")".to_owned()
        }
        Some("move") => cover_proposal(v),
        _ => s(v, "kind"),
    }
}

/// The message of a `decorationOverlap` finding: which decoration the frame's content meets, and what to do.
pub(super) fn overlap(v: &Value) -> String {
    let decoration =
        if truthy(v, "decorationText") { format!(" (\"{}\")", s(v, "decorationText")) } else { String::new() };
    let what =
        if has(v, "text") { format!("its text \"{}\"", s(v, "text")) } else { "its fill or a picture".to_owned() };
    let locale = if truthy(v, "locale") { format!(" ({})", s(v, "locale")) } else { String::new() };
    format!(
        "Decoration text \"{}\"{decoration} of template \"{}\"{locale} meets frame \"{}\": {what} lies on it ({} mm²) \
         — move the decoration text, give the frame a maxHeight or shorten its text; or set overlap: 'allow' on the \
         element or on the frame if they are meant to sit over each other",
        s(v, "element"),
        s(v, "template"),
        s(v, "frame"),
        s(v, "overlapMm2")
    )
}

/// A share of one as a percentage, to a tenth.
fn percent(v: f64) -> String {
    format!("{} %", js(round(v * 1000.0) / 10.0))
}

/// A length with its unit, to a tenth.
fn length(v: &Value) -> String {
    format!("{} {}", js(round(num(v, "value") * 10.0) / 10.0), s(v, "unit"))
}

/// What a page changed in one of its frames. `label` gives the printed number
/// of a page.
pub(crate) fn reflow(e: &ReflowEvent, label: impl Fn(usize) -> Option<String>) -> String {
    let frame = &e.frame;
    let tenth = |v: f64| js(round(v * 10.0) / 10.0);
    let cause = |word: &str| e.cause.as_ref().map_or_else(String::new, |c| format!(" {word} {c}"));
    match &e.change {
        &ReflowChange::Size { across, from, to } => {
            let by = tenth((to - from).abs());
            match (to > from, across) {
                (true, false) => format!("{frame} grew {by} mm"),
                (true, true) => format!("{frame} grew {by} mm wider"),
                (false, false) => format!("{frame} gave up {by} mm{}", cause("for")),
                (false, true) => format!("{frame} narrowed {by} mm{}", cause("for")),
            }
        }
        &ReflowChange::Move { across, from, to } => {
            let way = match (across, to > from) {
                (true, true) => "right",
                (true, false) => "left",
                (false, true) => "down",
                (false, false) => "up",
            };
            format!("{frame} moved {way} {} mm", tenth((to - from).abs()))
        }
        &ReflowChange::Pictures { scale } => format!("{frame}: picture at {}", percent(scale)),
        &ReflowChange::Text { scale } => format!("{frame}: text at {}", percent(scale)),
        &ReflowChange::Overflow { excess } => format!("{frame} overflows by {} mm", tenth(excess)),
        &ReflowChange::Continued { page, .. } => {
            format!("{frame} continued on page {}", label(page).unwrap_or_else(|| (page + 1).to_string()))
        }
        &ReflowChange::Covered { area } => {
            format!("{frame} lies under {} ({} mm²)", e.cause.as_deref().unwrap_or("another frame"), tenth(area))
        }
        ReflowChange::Outside { excess, past } => {
            let past = match past {
                FrameEdge::Trim => "the trim",
                FrameEdge::Bleed => "the bleed",
                FrameEdge::Frame(name) | FrameEdge::Group(name) => name,
            };
            format!("{frame} runs {} mm past {past}", tenth(*excess))
        }
        ReflowChange::Unconnected => {
            let name = e.cause.as_deref().unwrap_or_default();
            format!("connector {name} left out {frame} (not on the page)")
        }
    }
}
