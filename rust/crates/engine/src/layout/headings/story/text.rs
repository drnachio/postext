//! Text substitutions specific to a reflowable story.
use super::{Element, Fields};
use crate::layout::design::art::Source as _;
use serde_json::Value;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// Authored punctuation can decorate a page without creating an empty
/// paragraph or an entry in the reading order. Retain symbols like stars.
pub(super) fn readable(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
            || c.general_category() == GeneralCategory::OtherSymbol
    })
}

pub(super) fn title_parts(template: &str, level: u8) -> Option<(&str, String)> {
    let own = "{titleText}";
    let chapter = "{chapterTitle}";
    let at = template.find(own);
    let primary =
        if level == 1 && template.find(chapter).is_some_and(|p| at.is_none_or(|q| p < q)) { chapter } else { own };
    let (left, tail) = template.split_once(primary)?;
    let mut right = tail.replace(own, "");
    if level == 1 {
        right = right.replace(chapter, "");
    }
    Some((left, right))
}

fn number(name: &str) -> bool {
    ["number", "chapterNumber", "headingNumber"].iter().any(|k| name.starts_with(k))
}

/// A neutral story keeps the engine's prefix only when the design
/// prints a numeral. Without that prefix a standalone numeral supplies
/// the marker. Never derive a source position for a generated number.
pub(super) fn marker<'a>(items: impl Iterator<Item = &'a Value>, prefix: Option<&str>, fields: &Fields<'_>) -> String {
    for element in items {
        if element["kind"] != "text" {
            continue;
        }
        let text = element["content"].as_str().unwrap_or_default();
        if !text.split('{').skip(1).any(number) {
            continue;
        }
        if let Some(prefix) = prefix {
            return prefix.to_owned();
        }
        if let Some(key) = text.trim().strip_prefix('{').and_then(|v| v.strip_suffix('}'))
            && number(key)
            && key.bytes().all(|b| b.is_ascii_alphabetic())
        {
            let raw = fields.label(text, false, false).0.text;
            let number = raw.trim();
            return if number.is_empty() { String::new() } else { format!("{number} ") };
        }
    }
    String::new()
}

/// A tall text column beside a heading is read after the heading
/// and its byline, even when it begins at the leading page margin.
pub(super) fn title_first(items: &mut Vec<Element>, near: f64) {
    let Some(at) = items.iter().position(Element::is_title) else { return };
    let title = items[at].bounds;
    let apart = |e: &Element| e.bounds.right() <= title.x || title.right() <= e.bounds.x;
    let beside = |e: &Element| {
        matches!(e.content, super::Content::Label(_))
            && apart(e)
            && (e.bounds.y - title.y).abs() <= near
            && e.bounds.height > near * 7.5
    };
    if !items[..at].iter().any(beside) {
        return;
    }
    let (deferred, rest): (Vec<_>, Vec<_>) = items.drain(..at).partition(beside);
    let end = 1 + items[1..].iter().take_while(|e| !apart(e)).count();
    items.splice(end..end, deferred);
    items.splice(..0, rest);
}
