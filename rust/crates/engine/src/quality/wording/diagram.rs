//! The words of the findings about diagrams written as code.

use serde_json::Value;

use super::{has, js, num, round, s, truthy};

/// The message of a `diagram` finding.
pub(super) fn text(w: &Value) -> Option<String> {
    let what = format!("The diagram \"{}\"", s(w, "resourceId"));
    let lang = language(w);
    let name = or(w, "name", "");
    Some(match w["problem"].as_str()? {
        "syntaxError" if has(w, "line") => {
            let quoted = if truthy(w, "text") { format!(" (\"{}\")", s(w, "text")) } else { String::new() };
            let subset = if truthy(w, "format") { ", or the subset of it Postext reads" } else { "" };
            format!(
                "{what}: line {} could not be read{quoted} and was left out — check its {lang} syntax{subset}",
                s(w, "line")
            )
        }
        "syntaxError" => format!(
            "{what} could not be read as a diagram and prints as an empty box — check its {lang} syntax, or mark the \
             fence {{listing}} to print it as code"
        ),
        "typeUnsupported" => format!(
            "{what} is a {lang} {name} diagram, which Postext does not draw yet — it prints as an empty box; mark the \
             fence {{listing}} to print it as code"
        ),
        "styleIgnored" => format!(
            "{what} sets its own colours ({}), left out under diagrams.sourceStyles 'classes' — give the class a look \
             in diagrams.classes, or set diagrams.sourceStyles: 'honour'",
            or(w, "name", "style")
        ),
        "unknownClass" => {
            format!("{what} uses the class \"{name}\", which no diagrams.classes entry styles — it is drawn plain")
        }
        "unknownTheme" => format!(
            "{what} asks for the theme \"{name}\", which is neither built in nor in diagramThemes — it is drawn in the \
             book's theme"
        ),
        "chartDataMissing" => format!("{what} is a chart with no values to plot"),
        "scaled" => {
            let scale = if has(w, "scale") { num(w, "scale") } else { 1.0 };
            format!(
                "{what} is set at {} % of its size to fit its column, under diagrams.minScale — span the page \
                 (size=page), split it, or set it sideways (direction LR/TB)",
                js(round(scale * 100.0))
            )
        }
        "hairline" => format!(
            "{what} has strokes {} pt thick as set, under diagrams.print.minStrokeWidth — they may not print; thicken \
             edge.width or node.strokeWidth, or let it stand wider",
            or(w, "sizePt", "0")
        ),
        "staleHint" => format!(
            "{what} keeps a layout hint for the node \"{name}\", which it no longer has — the hint is dropped; move \
             the box again or take \"{name}\" out of its nudge attribute"
        ),
        "textTooSmall" => format!(
            "{what} has words {} pt high as set, under diagrams.print.minTextSize — let it stand wider (size=page) or \
             shorten its labels",
            or(w, "sizePt", "0")
        ),
        _ => return None,
    })
}

/// The name of the language the diagram is written in.
fn language(w: &Value) -> &'static str {
    if !truthy(w, "format") {
        return "Mermaid";
    }
    match w["format"].as_str() {
        Some("mermaid") => "Mermaid",
        Some("dot") => "Graphviz DOT",
        Some("d2") => "D2",
        Some("plantuml") => "PlantUML",
        _ => "undefined",
    }
}

/// The field, or `otherwise` when the finding does not carry it.
fn or(w: &Value, key: &str, otherwise: &str) -> String {
    if has(w, key) { s(w, key) } else { otherwise.to_owned() }
}
