//! Already parsed inline text. Coordinates in the transport, like those
//! of the book's marks, count UTF-16 code units.
use super::invalid;
use crate::{
    Inline, Result,
    markup::{Attributes, Marks, Span, Text},
    utf16::Utf16 as _,
};
use serde_json::Value;

pub(super) fn read(request: &Value) -> Result<Text> {
    let Some(spans) = request["spans"].as_array() else {
        return request["text"].as_str().map(|s| Text::plain(s, 0)).ok_or_else(|| invalid("text"));
    };
    let mut value = String::new();
    let mut runs = Vec::with_capacity(spans.len());
    let mut at = 0;
    for s in spans {
        let part = s["text"].as_str().ok_or_else(|| invalid("spans.text"))?;
        if part.is_empty() {
            continue;
        }
        let units = part.utf16_len();
        let marks = Marks {
            bold: s["bold"] == true,
            italic: s["italic"] == true,
            small_caps: s["smallCaps"] == true,
            underline: false,
            strike: false,
            character: None,
        };
        let mut attrs = Attributes::new();
        let mark = if s["tab"].is_object() {
            attrs = super::settings::tab_attrs(&s["tab"]["px"]);
            Some("tab")
        } else if s["fixedSpace"] == true {
            Some("fixed-gap")
        } else if s["labelTab"] == "gap" {
            Some("label-gap")
        } else if s["labelTab"] == "lead" {
            Some("label-lead")
        } else if s["upright"] == true {
            Some("upright")
        } else if s["combineUpright"] == true {
            Some("tcy")
        } else if let Some(name) = s["orientation"].as_str() {
            Some(name)
        } else if let Some(name) = s["script"].as_str() {
            Some(name)
        } else {
            s["direction"]["dir"].as_str()
        };
        if let Some(dir @ ("ltr" | "rtl")) = s["direction"]["dir"].as_str() {
            let id = s["direction"]["id"].as_u64().unwrap_or(at as u64);
            attrs.insert(crate::style::annotations::ISOLATE.into(), format!("{dir}/{id}"));
        }
        if let Some(lang) = s["direction"]["lang"].as_str() {
            attrs.insert("lang".to_owned(), lang.to_owned());
        }
        let (role, replacement) = if s["url"] == true {
            (Inline::Link(part.into()), Some(at..at))
        } else {
            (mark.map_or(Inline::Text, |name| Inline::Mark(name.into())), None)
        };
        // A link or decoration is a range over an uninterrupted span.
        // The placement pass annotates it later, without a shaping cut.
        runs.push(Span { range: at..at + units, marks, role, attrs, replacement });
        at += units;
        value.push_str(part);
    }
    let mut text = Text::plain(&value, 0);
    text.spans = runs.into();
    text.label =
        request["options"]["labelLength"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or_default().min(at);
    Ok(text)
}

/// A breakAt split is zero-width in the original UTF-16 text. Use
/// an internal mandatory separator so every subsequent line sees the
/// shifted measures and the usual hard-break justification rules.
pub(super) fn breaks(text: &mut Text, opts: &Value, rich: bool) -> Result<()> {
    if let Some(offset) = opts["breakAt"].as_u64().and_then(|v| usize::try_from(v).ok()) {
        if offset > 0 && offset < text.units() {
            let at = crate::source::byte_of(&text.value, offset).ok_or_else(|| invalid("options.breakAt"))?;
            let mut raw = text.value.to_string();
            raw.insert(at, '\u{2028}');
            let mut next = Text::plain(&raw, 0);
            let mut spans = text.spans.to_vec();
            for s in &mut spans {
                if s.range.start >= offset {
                    s.range.start += 1;
                }
                if s.range.end >= offset {
                    s.range.end += 1;
                }
                if let Some(range) = &mut s.replacement
                    && range.start >= offset
                {
                    range.start += 1;
                    range.end += 1;
                }
            }
            next.spans = spans.into();
            next.label = text.label;
            *text = next;
        }
    } else if rich && let Some(entries) = opts["givenBreaks"].as_array() {
        let offsets = entries.iter().map(|e| {
            (
                e["offset"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or_default(),
                e["hyphen"] == true,
                e["hash"].as_str(),
            )
        });
        text.given = crate::markup::given::Given::from_offsets(offsets, text.units()).map(Into::into);
        // An invalidated first line leaves an ordinary paragraph. In
        // particular it must not suppress the new break trace.
        if text.is_given() && text.kept_lines().is_empty() {
            text.given = None;
        }
    }
    Ok(())
}

/// Plain text collapses HTML whitespace. In formatted text, a newline
/// or an unaligned tab is a space of its run. A forced break is U+2028.
pub(super) fn normalize(text: &mut Text, rich: bool, tabs: bool) -> Option<Vec<u16>> {
    let source = &text.value;
    let ordinary = |c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c');
    if !rich {
        if source.starts_with(ordinary)
            || source.ends_with(ordinary)
            || source.contains("  ")
            || source.contains(['\t', '\n', '\r', '\x0c'])
        {
            let mut out = String::with_capacity(source.len());
            let mut pending = false;
            for c in source.chars() {
                if ordinary(c) {
                    pending = !out.is_empty();
                } else {
                    if pending {
                        out.push(' ');
                    }
                    out.push(c);
                    pending = false;
                }
            }
            *text = Text::plain(&out, 0);
        }
        return None;
    }
    let control = |c| matches!(c, '\n' | '\r' | '\x0c') || !tabs && c == '\t';
    if !source.contains(control) && !source.contains("  ") {
        return None;
    }
    let original = source.encode_utf16().collect();
    if source.contains(control) {
        text.value = source.replace(control, " ").into();
    }
    Some(original)
}

/// The line reader sees the spelling of a space run as one segment,
/// including tabs that do not address a stop.
pub(super) fn restore(item: &mut crate::tree::value::Value, original: &[u16], mut at: usize) {
    let Some(segments) = item["segments"].as_array_mut() else {
        return;
    };
    let mut group = None;
    let mut end = 0usize;
    let mut content = String::new();
    for i in 0..segments.len() {
        let t = segments[i]["text"].as_str().unwrap_or_default();
        let size = t.utf16_len();
        let whitespace = segments[i]["kind"] == "space" && t.bytes().all(|c| c == b' ');
        while original.get(at) == Some(&0xad) {
            at += 1;
        }
        if whitespace {
            let from = content.len();
            if let Some(raw) = original.get(at..at + size)
                && raw.iter().all(|c| matches!(*c, 9 | 10 | 12 | 13 | 32))
            {
                content.extend(raw.iter().map(|&c| char::from(c as u8)));
            } else {
                content.push_str(t);
            }
            if group.is_some() {
                let w = segments[end - 1]["width"].as_f64().unwrap_or_default()
                    + segments[i]["width"].as_f64().unwrap_or_default();
                segments[end - 1]["width"] = w.into();
                at += size;
                continue;
            }
            group = Some(from);
        } else {
            let before = content.len();
            content.push_str(t);
            if let Some(from) = group.take() {
                segments[end - 1]["text"] = content[from..before].into();
            }
        }
        if i != end {
            segments.swap(i, end);
        }
        at += size;
        end += 1;
    }
    if let Some(from) = group {
        segments[end - 1]["text"] = content[from..].into();
    }
    segments.truncate(end);
    item["text"] = content.into();
}
