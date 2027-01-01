//! Already parsed inline text. Coordinates in the transport, like those
//! of the book's marks, count UTF-16 code units.
use super::invalid;
use crate::{
    Inline, Result,
    markup::{Attributes, Marks, Span, Text},
    style::annotations,
    utf16::Utf16 as _,
};
use serde_json::Value;

pub(super) fn read(request: &Value, style: &mut crate::ParagraphStyle) -> Result<Text> {
    let Some(spans) = request["spans"].as_array() else {
        let s = request["text"].as_str().ok_or_else(|| invalid("text"))?;
        return Ok(Text::plain(s, 0));
    };
    let mut value = String::new();
    let mut runs = Vec::with_capacity(spans.len());
    let mut faces = super::marks::Faces::default();
    let mut at = 0;
    for (index, s) in spans.iter().enumerate() {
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
        if let Some(dots) = s.get("emphasisMark").filter(|d| d.is_object()) {
            let field = |key: &str| dots[key].as_str().unwrap_or("");
            attrs.insert(
                annotations::DOTS.into(),
                format!("{}/{}/{}", field("style"), field("fill"), field("position")),
            );
        }
        if s["inserted"] == true {
            attrs.insert(annotations::INSERTED.into(), String::new());
        }
        if let Some(dir @ ("ltr" | "rtl")) = s["direction"]["dir"].as_str() {
            let id = s["direction"]["id"].as_u64().unwrap_or(at as u64);
            attrs.insert(crate::style::annotations::ISOLATE.into(), format!("{dir}/{id}"));
        }
        if let Some(lang) = s["direction"]["lang"].as_str() {
            attrs.insert("lang".to_owned(), lang.to_owned());
        }
        // A book resolves the target and call number before composition.
        // The unplaced API receives their already composed labels.
        let reference = &s["ref"];
        let (role, replacement) = if let Some(key) = reference["resourceId"].as_str() {
            if reference["anchor"] == true {
                attrs.insert(annotations::REF_ANCHOR.into(), String::new());
            }
            if let Some(page) = reference["pageIndex"].as_u64() {
                attrs.insert(annotations::REF_PAGE.into(), page.to_string());
            }
            if reference["breakable"] != true {
                attrs.insert(super::super::label::WHOLE.into(), String::new());
            }
            (Inline::Reference(key.into()), None)
        } else if let Some(id) = s["footnote"]["id"].as_str() {
            (Inline::Footnote(id.into()), None)
        } else if let Some(label) = s["ruby"]["text"].as_str() {
            (Inline::Ruby(label.into(), s["ruby"]["group"] == true), None)
        } else if s["warichu"].is_object() {
            let note = &s["warichu"];
            let id = note["id"].as_u64().unwrap_or(at as u64);
            attrs.insert(annotations::FOLD.into(), id.to_string());
            for (field, key) in [("open", annotations::FOLD_OPEN), ("close", annotations::FOLD_CLOSE)] {
                if let Some(sign) = note[field].as_str() {
                    attrs.insert(key.into(), sign.into());
                }
            }
            (Inline::Mark("warichu".into()), None)
        } else if let Some(object) = super::objects::read(s, index, &mut attrs)? {
            if units != 1 {
                return Err(invalid("object placeholder"));
            }
            (object, None)
        } else if s["url"] == true {
            (Inline::Link(part.into()), Some(at..at))
        } else {
            (mark.map_or(Inline::Text, |name| Inline::Mark(name.into())), None)
        };
        if matches!(role, Inline::Footnote(_) | Inline::Reference(_) | Inline::Ruby(..))
            && let Some(script @ ("sub" | "sup")) = s["script"].as_str()
        {
            attrs.insert(annotations::SCRIPT.into(), script.to_owned());
        }
        // A link or decoration is a range over an uninterrupted span.
        // The placement pass annotates it later, without a shaping cut.
        let mut span = Span { range: at..at + units, marks, role, attrs, replacement };
        faces.apply(&mut span, s)?;
        runs.push(span);
        at += units;
        value.push_str(part);
    }
    let mut text = Text::plain(&value, 0);
    text.spans = runs.into();
    faces.set_style(style);
    Ok(text)
}

/// Links in a Western word keep their shaping context. In a row of
/// ideographs each range owns its cells, including two adjacent links
/// to the same target. Project their endpoints only for that solver.
pub(super) fn separate_links(request: &Value, text: &mut Text, style: &crate::ParagraphStyle) -> bool {
    let Some(spans) = request["spans"].as_array() else { return false };
    if !spans.iter().any(|s| s.get("links").is_some())
        || super::super::cjk::route(&text.value, style, false) != super::super::cjk::Route::Cells
    {
        return false;
    }
    let mut out = Vec::with_capacity(text.spans.len());
    let mut edges = Vec::new();
    let runs = spans.iter().filter(|s| s["text"].as_str().is_some_and(|s| !s.is_empty()));
    for (s, span) in runs.zip(text.spans.iter()) {
        edges.clear();
        if let Some(links) = s["links"].as_array()
            && matches!(span.role, Inline::Text)
        {
            for link in links {
                let (Some(a), Some(b)) = (link["start"].as_u64(), link["end"].as_u64()) else { continue };
                if a < b && b <= span.range.len() as u64 {
                    edges.extend([a as usize, b as usize]);
                }
            }
        }
        let mut run = span.clone();
        if !edges.is_empty() {
            edges.sort_unstable();
            let raw = s["text"].as_str().unwrap_or_default();
            let mut offsets = raw.encode_utf16().enumerate().peekable();
            for &i in &edges {
                let at = span.range.start + i;
                if at <= run.range.start || at >= run.range.end {
                    continue;
                }
                while offsets.next_if(|&(n, _)| n < i).is_some() {}
                if offsets.peek().is_some_and(|&(_, u)| (0xdc00..=0xdfff).contains(&u)) {
                    continue;
                }
                out.push(Span { range: run.range.start..at, ..span.clone() });
                run.range.start = at;
            }
        }
        out.push(run);
    }
    text.spans = out.into();
    true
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
