//! What the page of a part shows of its number and its title, for an edition
//! that has no pages of the print.
use super::super::{
    design::number_field,
    furniture::{PageTotals, Piece, RunningChapter, pieces, running_text},
};
use crate::{Block, BlockId, Document, ParsedChapter, Part, Styles, article::Front};
use serde_json::Value;

/// The elements of a design that the page of a part has. That page is a right
/// one when the design tells the two sides apart.
fn printed(elements: &[Value]) -> impl Iterator<Item = &Value> {
    let odd = elements.iter().any(|e| e["parity"] == "odd");
    let opener = elements.iter().any(|e| e["pages"] == "opener");
    elements.iter().filter(move |e| {
        let pages = e["pages"].as_str().filter(|s| !s.is_empty()).unwrap_or("all");
        e["enabled"] != false
            && !(odd && e["parity"] == "even")
            && (matches!(pages, "all" | "opener") || pages == "body" && !opener)
    })
}

/// The words with the number or the title of a part, in the order of the
/// design, and whether each one can hold marks. Without a design, the number
/// and the title stand together. There are none for a part without a page.
pub(crate) fn opening_words(
    doc: &Document,
    first: Option<&ParsedChapter>,
    styles: &Styles,
    b: &Block,
) -> Vec<(String, bool)> {
    if super::hidden(styles, b) {
        return vec![];
    }
    let attr = |name: &str| b.attrs.get(name).map_or("", |s| s.trim());
    let part = Part {
        block: BlockId::ELSEWHERE,
        opening: None,
        title: attr("title").into(),
        title_range: 0..0,
        number: attr("number").into(),
        palette: Default::default(),
        style: None,
    };
    let title = crate::markup::part::running(&part.title);
    let elements = styles.settings["parts"]["design"]["elements"].as_array().map_or(&[][..], Vec::as_slice);
    if elements.is_empty() {
        let words = format!("{}{}{title}", part.number, super::art::separator(styles, &part));
        return if words.trim().is_empty() { vec![] } else { vec![(words.trim().to_owned(), false)] };
    }
    let value = part.numeric_value();
    let front = Front::new(doc, first, &styles.locale);
    let mut found = vec![];
    for e in printed(elements).filter(|e| e["kind"] == "text") {
        let mut shows = false;
        let mut words = String::new();
        pieces(&e["content"].as_str().unwrap_or_default().replace("\\n", " "), |piece| {
            let name = match piece {
                Piece::Text(text) => return words.push_str(text),
                Piece::Field(name) => name,
            };
            let own = match name {
                "number" | "partNumber" => Some(part.number.to_string()),
                "titleText" | "partTitle" => Some(title.to_string()),
                _ => number_field(name, value, styles),
            };
            shows |= own.as_ref().is_some_and(|s| !s.trim().is_empty());
            words.push_str(&own.unwrap_or_else(|| match name.strip_prefix("attr.") {
                Some(key) => b.attrs.get(key).map_or(String::new(), |s| s.replace("\\n", " ")),
                None => {
                    let total = PageTotals::new(styles, Default::default());
                    running_text(&format!("{{{name}}}"), "", &total, &front, &RunningChapter::default(), Some(&part))
                }
            }));
        });
        if shows {
            let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
            found.push((words, e["inlineMarks"] == true));
        }
    }
    found
}
