//! Where a text, a resource or the settings name a resource. The reader of
//! the text decides what a reference is: one quoted in a listing stays.
use crate::{BlockKind, Inline, Parser, Result, Source};
use serde_json::Value;
use std::collections::BTreeSet;
use std::ops::Range;

/// The value of the last `id=…` or `#…` of some attributes, which is the
/// one that counts, with its place.
fn id_token(blob: &str) -> Option<Range<usize>> {
    let mut found = None;
    let mut at = 0;
    let mut open = true;
    while let Some(c) = blob[at..].chars().next() {
        let rest = &blob[at..];
        let after = |key: &str| {
            let value = rest.strip_prefix(key)?.trim_start();
            let value = value.strip_prefix(['=', '＝'])?.trim_start();
            Some(blob.len() - value.len())
        };
        if open && let Some(start) = after("id").or_else(|| (c == '#').then_some(at + 1)) {
            let value = &blob[start..];
            let close = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => Some((quote, quote)),
                Some('“') => Some(('“', '”')),
                Some('「') => Some(('「', '」')),
                _ => None,
            };
            let range = match close.filter(|_| c != '#') {
                Some((first, last)) => {
                    let start = start + first.len_utf8();
                    let end = blob[start..].find(last).map(|n| start + n)?;
                    at = end + last.len_utf8();
                    start..end
                }
                None => {
                    let end = value.find(char::is_whitespace).map_or(blob.len(), |n| start + n);
                    at = end;
                    start..end
                }
            };
            found = Some(range);
            open = false;
            continue;
        }
        if matches!(c, '"' | '\'') {
            // The value of another attribute.
            at += 1;
            at += rest[1..].find(c).map_or(rest.len() - 1, |n| n + 1);
            open = false;
            continue;
        }
        open = c.is_whitespace();
        at += c.len_utf8();
    }
    found.filter(|range| !range.is_empty())
}

/// Every reference of a text to a resource or a place, in reading order.
pub(super) fn references(text: &str) -> Result<Vec<Range<usize>>> {
    let mut out = Vec::new();
    if !["ref{", "resource", "art"].iter().any(|word| text.contains(word)) {
        return Ok(out);
    }
    let source = Source::new(text);
    let chapter = Parser::new().read(0, &source, &Value::Null)?;
    for (index, block) in chapter.blocks().enumerate() {
        let Some(place) = chapter.range(index) else { continue };
        let whole = place.bytes();
        if let BlockKind::Resource(id) = &block.kind {
            let raw = &text[whole.clone()];
            let attrs = raw.find('{').and_then(|open| Some(open + 1..open + raw[open..].find('}')?));
            if raw.trim_start().starts_with("::")
                && let Some(attrs) = attrs
                && let Some(token) = id_token(&raw[attrs.clone()])
            {
                let start = whole.start + attrs.start;
                if text[start + token.start..start + token.end] == **id {
                    out.push(start + token.start..start + token.end);
                }
            }
        }
        for panel in chapter.comic(index).iter().flat_map(|script| &script.panels) {
            if let Some(art) = panel.properties.sources.get("art")
                && let Some(place) = place_units(&source, place.start.utf16, art)
            {
                let raw = &text[place.clone()];
                let id = raw.trim_matches(|c: char| c.is_whitespace() || "\"'“”「」".contains(c));
                let start = place.start + raw.find(id).unwrap_or(0);
                out.push(start..start + id.len());
            }
        }
        for span in block.text.spans.iter().filter(|span| matches!(span.role, Inline::Reference(_))) {
            let Some(units) = block.text.original_range(span.range.clone()) else { continue };
            let Some(mark) = place_units(&source, place.start.utf16, &units) else { continue };
            let raw = &text[mark.start..whole.end.max(mark.start)];
            let inside = |open: &str| {
                let start = open.len();
                raw.strip_prefix(open)?.find('}').map(|n| start..start + n)
            };
            let token = match inside(":ref{") {
                Some(attrs) => id_token(&raw[attrs.clone()]).map(|r| attrs.start + r.start..attrs.start + r.end),
                None => ["\\ref{", "\\eqref{", "~\\ref{", "~\\eqref{"].into_iter().find_map(inside),
            };
            out.extend(token.map(|r| mark.start + r.start..mark.start + r.end));
        }
    }
    out.sort_by_key(|range| range.start);
    out.dedup();
    Ok(out)
}

fn place_units(source: &Source, origin: usize, units: &Range<usize>) -> Option<Range<usize>> {
    let at = |unit| source.at_utf16(origin + unit).ok().map(|offset| offset.utf8);
    Some(at(units.start)?..at(units.end)?)
}

/// The identifiers of `known` that a text names.
pub(super) fn named(text: &str, known: &BTreeSet<&str>) -> Result<BTreeSet<String>> {
    Ok(references(text)?.into_iter().map(|r| &text[r]).filter(|id| known.contains(id)).map(str::to_owned).collect())
}

/// The text with the references to `from` turned into ones to `to`.
pub(super) fn renamed(text: &str, from: &str, to: &str) -> Result<Option<String>> {
    if !text.contains(from) {
        return Ok(None);
    }
    let mut out = String::new();
    let mut last = 0;
    for range in references(text)?.into_iter().filter(|range| text[range.clone()] == *from) {
        out.push_str(&text[last..range.start]);
        out.push_str(to);
        last = range.end;
    }
    out.push_str(&text[last..]);
    Ok((last > 0).then_some(out))
}

fn cells(resource: &Value) -> impl Iterator<Item = &Value> {
    let rows = resource["table"]["model"]["rows"].as_array().into_iter().flatten();
    rows.flat_map(|row| row.as_array().into_iter().flatten())
}

/// What the caption, the note and the cells of a resource name.
pub(super) fn named_by(resource: &Value, known: &BTreeSet<&str>) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let texts = [&resource["caption"], &resource["note"]].into_iter().chain(cells(resource).map(|c| &c["content"]));
    for text in texts.filter_map(Value::as_str) {
        out.append(&mut named(text, known)?);
    }
    let pictures = cells(resource).filter_map(|cell| cell["image"]["resourceId"].as_str());
    out.extend(pictures.filter(|id| known.contains(id)).map(str::to_owned));
    Ok(out)
}

/// Rename a resource in what another one says and shows.
pub(super) fn rename_in(resource: &mut Value, from: &str, to: &str) -> Result<()> {
    let text = |node: Option<&mut Value>| -> Result<()> {
        if let Some(node) = node
            && let Some(text) = node.as_str().map(|text| renamed(text, from, to)).transpose()?.flatten()
        {
            *node = text.into();
        }
        Ok(())
    };
    text(resource.get_mut("caption"))?;
    text(resource.get_mut("note"))?;
    let rows = resource.pointer_mut("/table/model/rows").and_then(Value::as_array_mut);
    for cell in rows.into_iter().flatten().filter_map(Value::as_array_mut).flatten() {
        text(cell.get_mut("content"))?;
        if let Some(id) = cell.pointer_mut("/image/resourceId").filter(|id| **id == *from) {
            *id = to.into();
        }
    }
    Ok(())
}

/// Whether a design of the settings shows a resource.
pub(super) fn shown_in(settings: &Value, id: &str) -> bool {
    match settings {
        Value::Array(list) => list.iter().any(|node| shown_in(node, id)),
        Value::Object(object) => {
            object.iter().any(|(key, node)| if key == "resourceId" { node == id } else { shown_in(node, id) })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_those_that_the_reader_sees() {
        let text = "---\ntitle: a\n---\n\nVéase :ref{id=\"a\"}, :ref{kind=\"id=x\" #b} y \\ref{c}.\n\n```\n:ref{id=\"a\"}\n```\n\n::resource{id=\"d\"}\n\n::resource{ id=“a” }\n";
        let found: Vec<_> = references(text).unwrap().into_iter().map(|r| &text[r]).collect();
        assert_eq!(found, ["a", "b", "c", "d", "a"]);
        let next = renamed(text, "a", "larger").unwrap().unwrap();
        assert_eq!(next.matches("larger").count(), 2);
        assert!(next.contains("```\n:ref{id=\"a\"}\n```"));
        assert_eq!(renamed("a word", "a", "b").unwrap(), None);
    }

    #[test]
    fn a_panel_names_its_picture() {
        let text = ":::page{split=\"1\"}\n::panel{art=\"one\"}\nAna: Hola.\n::panel{art=two}\n:::\n";
        let found: Vec<_> = references(text).unwrap().into_iter().map(|r| &text[r]).collect();
        assert_eq!(found, ["one", "two"]);
    }
}
