//! Findings about composed pages, their frames and modules, the labels over
//! a figure, die-cuts and comic pages.
use super::{around, composed, edition, has, hint, is, join, js, list, next, num, percent, quoted, s, say, truthy};
use serde_json::{Value, json};

/// The line of a finding about a composed page, or `None` for another kind.
pub(super) fn text(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "templateUnknown" if is(w, "template", "") => {
            "::::page names no template — write ::::page{template=\"…\"}; its content is set in the flow".into()
        }
        "templateUnknown" => format!(
            "Unknown page template \"{}\" — no pageTemplates entry has this id; the page's content is set in \
             the flow",
            f("template")
        ),
        "slotUnknown" => format!(
            r#"Slot "{}" is no frame of template "{}" — the content goes to the flow frame{}"#,
            f("slot"),
            f("template"),
            around(w, "frame", r#" ""#, r#"""#)
        ),
        "repeatOverflow" => {
            let plural = if num(w, "max") == 1. { "" } else { "s" };
            let to = if truthy(w, "flowFrame") {
                format!(r#"the flow frame "{}""#, f("flowFrame"))
            } else {
                "the flow after the page".into()
            };
            format!(
                "Grid \"{}\" of template \"{}\" holds {} item{plural} — item {} of \"{}\" goes to {to}; raise \
                 repeat.max or move the item to another page",
                f("group"),
                f("template"),
                f("max"),
                f("item"),
                f("frame")
            )
        }
        "lookUnknown" => format!(
            "Frame \"{}\" of template \"{}\" names the look \"{}\", which frameLooks does not have{} — the \
             frame wears its style and its template look",
            f("frame"),
            f("template"),
            f("look"),
            hint(w)
        ),
        "moduleUnknown" => module(w),
        "moduleAsPage" => format!(
            "Template \"{0}\" is a module — a module is stacked in a page with :::module{{template=\"{0}\"}}, \
             never laid as a page; the page's content is set in the flow",
            f("template")
        ),
        "moduleNested" => format!(
            "Module \"{}\" inside a module of template \"{}\" — a module does not hold modules; its content is \
             the outer module's",
            f("module"),
            f("template")
        ),
        "moduleNameRejected" if is(w, "reason", "taken") => format!(
            "Another module of the page is named \"{}\" — this one is named \"{}\"; give each module its own \
             name",
            f("name"),
            f("used")
        ),
        "moduleNameRejected" => format!(
            "Module name \"{}\" holds a space, \".\", \"#\", \"[\" or \"]\" — the module is named \"{}\"",
            f("name"),
            f("used")
        ),
        "slotEmpty" => format!(
            "Frame \"{0}\" of template \"{1}\" receives no content — give it a slot=\"{0}\" piece, or mark the \
             frame optional",
            f("frame"),
            f("template")
        ),
        "frameOverflow" => overflow(w),
        "frameCovered" => covered(w),
        "frameOutsideArea" => outside(w),
        "frameContinuationLimit" => format!(
            "Frame \"{}\" of template \"{}\" went on to {} added pages, the most a composed page may add, and \
             is still {} mm short — the rest is printed past the frame's foot; give the frame there more room, or \
             shorten the text",
            f("frame"),
            f("template"),
            f("pages"),
            f("overflowMm")
        ),
        "dieCutUnknown" if truthy(w, "die") => {
            let known = list(w, "known");
            let has = if known.is_empty() { String::new() } else { format!(" (it has {})", join(known, ", ", quoted)) };
            format!(
                ":::diecut names the die \"{}\", which dieCuts.shapes does not have{has} — its pages are set on \
                 their own and nothing cuts them",
                f("die")
            )
        }
        "dieCutUnknown" => {
            ":::diecut names no die (die=\"…\") — its pages are set on their own and nothing cuts them".into()
        }
        _ => return label(w).or_else(|| comic(w)),
    })
}

/// A module without a template, or in a page that does not stack modules.
fn module(w: &Value) -> String {
    let name = s(w, "module");
    if is(w, "reason", "unknown") {
        if name.is_empty() {
            ":::module names no template — write :::module{template=\"…\"}; its content goes to the flow frame".into()
        } else {
            format!(
                "Unknown module \"{name}\" — no pageTemplates entry has this id; the module's content goes to the \
                 flow frame"
            )
        }
    } else if is(w, "reason", "notModule") {
        format!(
            "Template \"{name}\" is no module — give it role: \"module\" to stack it in a page; the module's \
             content goes to the flow frame"
        )
    } else {
        format!(
            "Template \"{}\" has no modules group — give one of its groups modules: true; module \"{}\" is not \
             laid and its content goes to the flow frame",
            s(w, "template"),
            s(w, "name")
        )
    }
}

/// The frame a finding is about, with its template and edition.
fn frame(w: &Value) -> String {
    format!(r#"Frame "{}" of template "{}"{}"#, s(w, "frame"), s(w, "template"), edition(w))
}

/// The proposals of a finding after a lead, or another text without any.
fn fixes(w: &Value, lead: &str, print: fn(&Value) -> String, without: &str) -> String {
    match list(w, "proposals") {
        [] => without.into(),
        all => format!("{lead}{}", join(all, "; or ", print)),
    }
}

/// A frame too short for its content, what was tried and what would fit it.
fn overflow(w: &Value) -> String {
    let steps = match list(w, "stepsTried") {
        [] => String::new(),
        all => {
            let step = |step: &Value| json!({ "step": step, "scale": w["scale"], "imageScale": w["imageScale"] });
            format!(" after {}", join(all, ", ", |v| composed::fit_step(&step(v))))
        }
    };
    let fixes = fixes(
        w,
        "; to fit: ",
        composed::overflow_proposal,
        "; give it more height (height, maxHeight), chain it to another frame with next, or shorten the \
         text",
    );
    format!(
        "{} is {} mm short of its content{steps} — the rest is printed past the frame's foot{fixes}",
        frame(w),
        s(w, "overflowMm")
    )
}

/// Ink hidden under a frame painted over it.
fn covered(w: &Value) -> String {
    let what = if has(w, "text") {
        quoted(&w["text"])
    } else if has(w, "picture") {
        format!("the picture {}", quoted(&w["picture"]))
    } else {
        "its ink".into()
    };
    let fixes = fixes(w, "; to uncover it: ", composed::cover_proposal, "");
    format!(
        "{} lies under frame \"{}\" ({} mm² of {what} hidden){fixes}; or set overlap: 'allow' on either \
         frame if the art is meant to sit over it",
        frame(w),
        s(w, "coveredBy"),
        s(w, "overlapMm2")
    )
}

/// Ink past the trim, the bleed or the box a frame is anchored inside.
fn outside(w: &Value) -> String {
    let past = match w["past"].as_str() {
        Some("trim") => "the trim (its text is cut there)".into(),
        Some("bleed") => "the bleed".into(),
        _ => format!(r#"the {} "{}" it is anchored inside"#, s(w, "past"), or_empty(w, "target")),
    };
    let edges = &w["sides"];
    let sides: Vec<_> = ["top", "right", "bottom", "left"]
        .into_iter()
        .filter(|side| has(edges, side))
        .map(|side| format!("{side} {} mm", s(edges, side)))
        .collect();
    let sides = if sides.is_empty() { String::new() } else { format!(" ({})", sides.join(", ")) };
    let fixes = fixes(w, "; to bring it in: ", composed::outside_proposal, "; move or shrink the frame");
    format!(
        "{} runs {} mm past {past}{sides}{fixes}; or set overlap: 'allow' on the frame if it hangs out on \
         purpose",
        frame(w),
        s(w, "excessMm")
    )
}

/// A field, or empty text when it is absent.
fn or_empty(w: &Value, key: &str) -> String {
    if has(w, key) { s(w, key) } else { String::new() }
}

/// The first names a figure does have, or nothing.
fn known(w: &Value) -> Option<String> {
    let all = list(w, "known");
    let more = if all.len() > 6 { "…" } else { "" };
    (!all.is_empty()).then(|| format!("use one of {}{more}", join(&all[..all.len().min(6)], ", ", quoted)))
}

/// Labels, anchors and connectors over a figure.
fn label(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    let name = || {
        format!(
            r#"Label "{}"{} of "{}"{}"#,
            f("text"),
            around(w, "anchor", r#" at anchor ""#, r#"""#),
            f("resourceId"),
            edition(w)
        )
    };
    Some(match w["kind"].as_str()? {
        // The end of a connector, at an anchor of the picture in its frame.
        "labelAnchorUnknown" if has(w, "connector") => {
            let why = if truthy(w, "resourceId") {
                format!(r#""{}" has no such anchor"#, f("resourceId"))
            } else {
                "the frame holds no picture on this page".into()
            };
            let known = known(w).map_or_else(String::new, |names| format!("; {names}"));
            format!(
                "Connector \"{}\" ends at anchor \"{}\" of the picture in frame \"{}\"{}: {why} — that end is left \
                 out{known}",
                f("connector"),
                f("anchor"),
                or_empty(w, "frame"),
                edition(w)
            )
        }
        "labelAnchorUnknown" => {
            let fix = known(w).map_or_else(
                || "add the anchor to the resource".into(),
                |names| format!("{names}, add the anchor to the resource,"),
            );
            format!(
                "Label at anchor \"{}\" of \"{}\"{}: the resource has no such anchor — the label is not drawn; \
                 {fix} or place it with at=\"x% y%\"",
                f("anchor"),
                f("resourceId"),
                edition(w)
            )
        }
        "anchorUnlabelled" => format!(
            "Anchor \"{0}\" of \"{1}\" names the label style \"{2}\" but no label of the figure stands at \
             it{3} — add ::label[…]{{at=\"{0}\"}}, or drop the anchor's style",
            f("anchor"),
            f("resourceId"),
            f("style"),
            around(w, "locale", " in ", "")
        ),
        "labelOverflow" => {
            let width =
                if num(w, "widthPct") > 0. { format!(" ({}% of the picture)", f("widthPct")) } else { String::new() };
            format!(
                "{} is wider than its measure{width} even at {}% — it runs past it; widen the anchor's width, \
                 shorten the label, or lower the style's minScale",
                name(),
                percent(w, "scale")
            )
        }
        "labelOverlap" => {
            let count = num(w, "count");
            let more = if count > 1. { format!(" and {} more", js(count - 1.)) } else { String::new() };
            if has(w, "withSymbol") {
                format!(
                    "{} runs onto symbol {} of the picture (an avoid zone){more} — move the anchor, narrow the label's \
                     width, shorten the words in this edition, or set overlap: 'allow' on the anchor if the source \
                     prints it so",
                    name(),
                    f("withSymbol")
                )
            } else {
                format!(
                    "{} runs into \"{}\"{}{more} — move an anchor, narrow the label's width or shorten the words in \
                     this edition",
                    name(),
                    f("with"),
                    around(w, "withAnchor", r#" at ""#, r#"""#)
                )
            }
        }
        _ => return None,
    })
}

/// Comic pages, their panels and balloons.
fn comic(w: &Value) -> Option<String> {
    let f = |key| s(w, key);
    Some(match w["kind"].as_str()? {
        "comicSplitSyntax" => format!("A comic page's split cannot be read as written: {}", f("message")),
        "comicSplitOverflow" => {
            format!("The sizes of a comic page's split add up to {} % — they are scaled down to fit", f("total"))
        }
        "comicPanelCount" => {
            let (panels, cells) = (num(w, "panels"), num(w, "cells"));
            let rest = if panels > cells {
                format!("{} are not set", js(panels - cells))
            } else {
                format!("{} cells stay empty", js(cells - panels))
            };
            format!("A comic page has {} panels and its split {} cells — the last {rest}", f("panels"), f("cells"))
        }
        "comicStrayText" => format!(
            "\"{}\" is not a script line (key: text) or sits before the first ::panel — it is lettered as a \
             caption",
            f("text")
        ),
        "comicUnknownBalloonStyle" => {
            format!(r#"Unknown balloon style "{}" — the line takes the default style of its key"#, f("style"))
        }
        "comicUnknownArt" => format!(
            r#"A comic panel names "{}", which is no picture resource — the panel is set empty"#,
            f("resourceId")
        ),
        "comicPanelLetterbox" => format!(
            "Panel {} cannot hold the safe area of \"{}\" under a crop — the picture is shown whole within \
             bands of the panel background",
            next(w, "panel"),
            f("resourceId")
        ),
        "comicBalloonOverflow" => {
            let mut reasons = join(list(w, "reasons"), ", ", say);
            if reasons.is_empty() {
                reasons.push_str("crowded");
            }
            format!(
                "A balloon of panel {} does not fit cleanly ({reasons}) — shorten the line, enlarge the panel or \
                 pin it with at=",
                next(w, "panel")
            )
        }
        "comicUnknownSpeaker" => format!(
            "No picture of this comic page marks the speaker \"{}\" and no cast entry names it — its tails \
             point off the panel",
            f("speaker")
        ),
        "comicPanelFrame" => panel(w),
        "comicAnchorOutsideSafeArea" => format!(
            "The anchor \"{}\" of \"{}\" lies outside the picture's safe area — a crop may cut it off",
            f("anchorId"),
            f("resourceId")
        ),
        _ => return None,
    })
}

/// A panel whose box or text cannot be set as asked.
fn panel(w: &Value) -> String {
    let panel = next(w, "panel");
    let place = match w["reason"].as_str() {
        Some("unknownBox") => {
            return format!(
                "Panel {panel} names the box style \"{}\", which no callout style defines — the panel keeps its \
                 panel style",
                or_empty(w, "style")
            );
        }
        Some("textOverflow") => {
            let over = if has(w, "overflowMm") { s(w, "overflowMm") } else { "0".into() };
            return format!(
                "The text of panel {panel} does not fit its frame ({over} mm over) — the rest is clipped; shorten \
                 it or give the panel a larger cell"
            );
        }
        Some("strip") => "of a strip",
        Some("spread") => "of a spread",
        _ => "in a vertical or right-to-left document",
    };
    format!(
        "Panel {panel} is a text panel {place} — its frame takes no text there, and the text is set in the \
         flow after the comic"
    )
}
