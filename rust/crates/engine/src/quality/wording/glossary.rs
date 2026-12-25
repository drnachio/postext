//! The words of a glossary's findings: its entries, its uses and its margin notes.

use serde_json::Value;

use super::{has, s};

/// The message of a `glossary`, `glossaryMarginUnplaced` or `glossaryUnmarkedUse` finding.
pub(super) fn text(w: &Value) -> Option<String> {
    let id = s(w, "id");
    if w["kind"] == "glossaryUnmarkedUse" {
        let text = s(w, "text");
        return Some(format!(
            "\"{text}\" is written out where the glossary entry \"{id}\" could be cited: it reads no first use and \
             adds no page to the list. Write :gls{{{id}}}, or set check: false on the entry"
        ));
    }
    if w.get("reason").is_some() {
        return Some(margin(w, &id));
    }
    Some(match w["problem"].as_str()? {
        "undefinedTerm" => format!(
            "The glossary use \":gls{{{id}}}\" names no entry: its id prints as written. Define \"{id}\" in a \
             :::terms block of the book, or correct the id"
        ),
        "duplicateId" => format!(
            "The glossary entry \"{id}\" is defined twice: the first definition counts. Give one of them another id"
        ),
        "unreadable" => {
            let message = if has(w, "message") { s(w, "message") } else { "not YAML".to_owned() };
            format!(
                "A :::terms block could not be read ({message}): its entries are left out. Write one entry per id, \
                 as \"id:\" followed by its indented fields"
            )
        }
        "noId" => "An entry of a :::terms list has no \"id\": it is left out. Give it an id, or write the entries as \
                   a map keyed by id"
            .to_owned(),
        "seeUnknown" => format!(
            "The glossary entry \"{id}\" sends the reader to \"{}\", which no entry defines: the reference is left out",
            s(w, "target")
        ),
        _ => return None,
    })
}

/// Why a definition stays out of the margin, and what becomes of it.
fn margin(w: &Value, id: &str) -> String {
    let reason = match w["reason"].as_str() {
        Some("narrow") => "the margin is narrower than four of the note's ems",
        Some("long") => "it runs past glossary.margin.maxLines",
        Some("full") => "the notes above it and the foot of the page leave it no room",
        Some("vertical") => "margin notes are set beside horizontal text only",
        _ => "undefined",
    };
    let handling = if w["handling"] == "footnote" {
        "It is set as a footnote of the use"
    } else {
        "It is left out (glossary.margin.fallback: none)"
    };
    format!("The definition of \"{id}\" does not go in the margin: {reason}. {handling}")
}
