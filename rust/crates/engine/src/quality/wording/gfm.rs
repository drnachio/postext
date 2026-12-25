//! The words of the findings about GitHub-flavoured Markdown.

use serde_json::Value;

use super::s;

/// The message of a `gfmConverted`, `gfmImageUnresolved` or `gfmInlineImage` finding.
pub(super) fn text(w: &Value) -> Option<String> {
    match w["kind"].as_str() {
        Some("gfmImageUnresolved") => {
            return Some(format!(
                "The image \"{}\" names no picture of the book — it is left out; add the file to the resources",
                s(w, "src")
            ));
        }
        Some("gfmInlineImage") => {
            return Some(format!(
                "The image \"{}\" stands inside a line of text — it is left out; put it on a line of its own",
                s(w, "src")
            ));
        }
        _ => {}
    }
    Some(match w["construct"].as_str()? {
        "table" => format!("A pipe table is set as the table resource \"{}\"", s(w, "resourceId")),
        "image" => format!("An image is set as the picture resource \"{}\"", s(w, "resourceId")),
        "break" => "A thematic break is set as a section break (bodyText.sectionBreak)".to_owned(),
        "referenceLink" => "A reference link is set as a link".to_owned(),
        "autolink" => "An autolink is set as a link".to_owned(),
        _ => return None,
    })
}
