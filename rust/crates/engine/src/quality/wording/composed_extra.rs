//! The words of the findings about composed pages: their names, their jumps, their spreads and their overlays.

use serde_json::Value;

use super::{has, js, num, s, truthy};

/// The message of a composed page's finding, or `None` when its kind is worded elsewhere.
pub(super) fn text(w: &Value) -> Option<String> {
    let template = s(w, "template");
    let slot = s(w, "slot");
    Some(match w["kind"].as_str()? {
        "duplicatePageId" => format!(
            "Duplicate page id \"{}\" — already declared on page {}; give each ::::page a unique id",
            s(w, "id"),
            next(w, "firstPageIndex")
        ),
        "duplicatePageLabel" => format!(
            "Duplicate printed page label \"{}\" — already printed on page {}",
            s(w, "label"),
            next(w, "firstPageIndex")
        ),
        "pageLabelOutOfSequence" => format!(
            "Printed page label \"{}\" follows \"{}\" (expected \"{}\")",
            s(w, "label"),
            s(w, "previousLabel"),
            s(w, "expectedLabel")
        ),
        "continueTargetMissing" => jump(w, &template),
        "spreadMismatch" if truthy(w, "templateSpread") => format!(
            "Template \"{template}\" is a spread — the page is laid over two facing pages; write \
             ::::page{{template=\"{template}\" spread}}"
        ),
        "spreadMismatch" => format!(
            "Template \"{template}\" is a single page — the page is laid on one page; drop spread from the fence, or \
             use a template with spread: true"
        ),
        "overlayOutsideComposedPage" => {
            let anchor = if truthy(w, "anchor") { format!(" (#{})", s(w, "anchor")) } else { String::new() };
            format!(
                "Overlay exercise{anchor} stands outside any ::::page fence — move it inside a composed page or drop \
                 overlay"
            )
        }
        "overlayFrameUnknown" => {
            let part = if truthy(w, "slot") { format!("slot \"{slot}\"") } else { "bar".to_owned() };
            format!(
                "Overlay {part} names frame \"{}\", which template \"{template}\" does not have{}",
                s(w, "frame"),
                known(w)
            )
        }
        "overlayRegionMissing" => format!(
            "Overlay slot \"{slot}\" on template \"{template}\" has no valid at=\"#frame\" or rect=\"x y w h\" region"
        ),
        "overlayRegionOutOfBounds" => format!(
            "Overlay slot \"{slot}\" on template \"{template}\" runs {} mm past the page trim",
            s(w, "excessMm")
        ),
        "overlayRegionOverlap" => format!(
            "Overlay slot \"{slot}\" overlaps \"{}\" on template \"{template}\" ({} mm²)",
            s(w, "withSlot"),
            s(w, "overlapMm2")
        ),
        "decorationPairOverlap" => format!(
            "Decoration \"{}\" overlaps \"{}\" on template \"{template}\" ({} mm²; move {} by {} pt / {} mm)",
            s(w, "element"),
            s(w, "withElement"),
            s(w, "overlapMm2"),
            s(w, "direction"),
            s(w, "displacementPt"),
            s(w, "displacementMm")
        ),
        "imageSliceClamped" => {
            let axis = match w["axis"].as_str() {
                Some("both") => "width and height",
                Some("x") => "width",
                _ => "height",
            };
            format!(
                "Nine-slice insets on \"{}\" (resource \"{}\") exceeded the available {axis} ({} mm > {} mm) and were \
                 clamped proportionally",
                s(w, "element"),
                s(w, "resourceId"),
                s(w, "insetsMm"),
                s(w, "availableMm")
            )
        }
        _ => return None,
    })
}

/// A story that jumps to a page this chapter does not have after it.
fn jump(w: &Value, template: &str) -> String {
    let (frame, target) = (s(w, "frame"), s(w, "target"));
    if has(w, "fromChapter") {
        return format!(
            "A story of chapter {} jumps to page \"{target}\" (frame \"{frame}\" of template \"{template}\"), and this \
             chapter has no ::::page{{id=\"{target}\"}} fence with a known template — the rest is not set; give the \
             page its fence back, or fix the name in the chapter that sends the story",
            next(w, "fromChapter")
        );
    }
    if truthy(w, "before") {
        return format!(
            "Frame \"{frame}\" of template \"{template}\" jumps to page \"{target}\", which comes before it — the rest \
             goes on on the next page; move the ::::page{{id=\"{target}\"}} fence after this page, or name a later one"
        );
    }
    format!(
        "Frame \"{frame}\" of template \"{template}\" jumps to page \"{target}\", and no ::::page{{id=\"{target}\"}} \
         fence follows — the rest goes on on the next page; give a later page fence that id, or fix the name"
    )
}

/// The frames the template does have, in brackets, when the finding lists any.
fn known(w: &Value) -> String {
    match w["known"].as_array() {
        Some(names) if !names.is_empty() => {
            let names: Vec<String> = names.iter().map(super::say).collect();
            format!(" (known: {})", names.join(", "))
        }
        _ => String::new(),
    }
}

/// An index counted from one.
fn next(w: &Value, key: &str) -> String {
    js(num(w, key) + 1.0)
}
