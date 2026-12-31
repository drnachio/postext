//! Index and anchor expressions are removed before block recognition. An
//! invisible mark can precede a heading, directive, or entire paragraph.
use super::{Annotation, Projection, Writer, attrs, fence, units};
use crate::markup::Attributes;
use std::ops::Range;

struct Mark<'a> {
    kind: &'static str,
    whole: Range<usize>,
    label: &'a str,
    prefix: usize,
    attrs: Attributes,
}

fn label_end(s: &str) -> Option<usize> {
    let mut escape = false;
    for (i, c) in s.char_indices() {
        if !escape && c == ']' {
            return Some(i);
        }
        escape = !escape && c == '\\';
    }
    None
}

fn read(t: &str, at: usize, prev: Option<char>) -> Option<Mark<'_>> {
    if t.starts_with('[') && !matches!(prev, Some(']' | '\\' | '!')) && !t.starts_with("[^") {
        let rest = &t[1..];
        let end = label_end(rest)?;
        let tail = rest[end..].strip_prefix("]{#")?;
        let (id, _) = tail.split_once('}')?;
        if end == 0
            || !id.starts_with(|c: char| c.is_alphanumeric() || c == '_')
            || !id.chars().all(|c| c.is_alphanumeric() || "_.:-".contains(c))
        {
            return None;
        }
        return Some(Mark {
            kind: "anchor",
            whole: at..at + 5 + end + id.len(),
            label: &rest[..end],
            prefix: 1,
            attrs: Attributes::from([("id".into(), id.to_owned())]),
        });
    }
    if matches!(prev, Some(':' | '\\')) {
        return None;
    }
    let kind = if t.starts_with(":index") {
        "index"
    } else if t.starts_with(":anchor{") {
        "anchor"
    } else {
        return None;
    };
    let mut cut = kind.len() + 1;
    let prefix = cut + 1;
    let label = if let Some(rest) = t[cut..].strip_prefix('[') {
        let end = label_end(rest)?;
        cut += end + 2;
        &rest[..end]
    } else {
        ""
    };
    let mut props = Attributes::new();
    if let Some(tail) = t[cut..].strip_prefix('{')
        && let Some((blob, _)) = tail.split_once('}')
    {
        props = attrs(blob);
        cut += blob.len() + 2;
    }
    if cut == kind.len() + 1 || kind == "anchor" && props.get("id").is_none_or(|id| id.trim().is_empty()) {
        return None;
    }
    Some(Mark { kind, whole: at..at + cut, label, prefix, attrs: props })
}

/// The inline code of a line, with its marks.
fn code_spans(line: &str) -> Vec<Range<usize>> {
    let mut spans = vec![];
    let mut at = 0;
    let mut fuel = line.len().saturating_mul(48);
    while let Some(start) = line[at..].find(['\\', '\x60']).map(|n| at + n) {
        if line.as_bytes()[start] == b'\\' {
            at = start + 1 + line[start + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        let (open, bytes) = super::super::code::ticks(&line[start..], &mut fuel);
        at = start + bytes;
        if bytes > open {
            spans.push(start..at);
        }
    }
    spans
}

fn scan(line: &str) -> Vec<Mark<'_>> {
    let mut marks = vec![];
    if !line.contains(":index") && !line.contains(":anchor{") && !line.contains("]{#") {
        return marks;
    }
    let code = code_spans(line);
    // A mark can hold inline code whole, but does not begin or end inside it.
    let cut = |r: &Range<usize>| {
        let near = &code[code.partition_point(|c| c.end <= r.start)..];
        let holds = |c: Option<&Range<usize>>, at: usize| c.is_some_and(|c| c.start < at && at < c.end);
        holds(near.first(), r.start) || holds(near.get(near.partition_point(|c| c.end <= r.end)), r.end)
    };
    let mut pos = 0;
    let mut fuel = line.len().saturating_mul(32);
    while let Some(k) = line[pos..].find([':', '[']) {
        pos += k;
        let s = &line[pos..];
        let prev = line[..pos].chars().next_back();
        if let Some(m) = read(s, pos, prev).filter(|m| !cut(&m.whole)) {
            pos = m.whole.end;
            marks.push(m);
        } else {
            if s.starts_with('[') && !s.contains(']') {
                fuel = fuel.saturating_sub(s.len());
                if fuel == 0 {
                    break;
                }
            }
            pos += 1;
        }
    }
    marks
}

/// Unit of the character a mark without a wording belongs to.
fn stand(text: &str, byte: usize, unit: usize) -> usize {
    let blank = [' ', '\t', '\r'];
    let before = text[..byte].trim_end_matches(blank);
    if let Some(c) = before.chars().next_back().filter(|c| *c != '\n') {
        return unit - (byte - before.len()) - c.len_utf16();
    }
    let after = &text[byte..];
    unit + after.len() - after.trim_start_matches([' ', '\t', '\r', '\n']).len()
}

/// An index mark or anchor crossing a soft line ending was incomplete
/// when the individual source lines were read. Try the same grammar on
/// the joined paragraph. Keep offsets here in its UTF-16 coordinates
/// until the inline reader maps all marks back to the original source.
pub(in crate::markup) fn wrapped(text: &str, starts: &[usize]) -> Vec<(usize, Annotation)> {
    if starts.len() < 2 {
        return Vec::new();
    }
    let mut found = Vec::new();
    let (mut byte, mut unit) = (0, 0);
    for m in scan(text) {
        let start = unit + units(&text[byte..m.whole.start]);
        let raw = &text[m.whole.clone()];
        byte = m.whole.end;
        unit = start + units(raw);
        let next = starts.partition_point(|&s| s <= start);
        if starts.get(next).is_none_or(|&line| line >= unit) || raw.contains('\u{2028}') {
            continue;
        }
        let anchor = if m.label.is_empty() {
            let at = stand(text, m.whole.start, start);
            if at < start { at } else { unit + text[byte..].len() - text[byte..].trim_start_matches([' ', '\t']).len() }
        } else {
            start + m.prefix
        };
        let mark = Annotation {
            name: m.kind.into(),
            label: m.label.into(),
            attrs: m.attrs,
            range: start as i64..unit as i64,
            anchor: anchor as i64,
        };
        found.push((raw.len(), mark));
    }
    found.reverse();
    found
}

pub(super) fn extract(projection: &mut Projection<'_>, fences: bool) {
    let mut out = Writer::default();
    let mut pending = Vec::new();
    // Where each mark stands in the new text. Without a wording it looks
    // around once that text is whole.
    let mut places = Vec::new();
    let mut offset = 0;
    let mut code: Option<&str> = None;
    for raw in projection.text.split_inclusive('\n') {
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let literal = if let Some(marker) = code {
            if line.trim().starts_with(marker) && line.trim().trim_matches(marker.chars().next().unwrap()).is_empty() {
                code = None;
            }
            true
        } else if fences && let Some((m, ..)) = fence(line) {
            code = Some(m);
            true
        } else {
            false
        };
        let marks = if literal { vec![] } else { scan(line) };
        if marks.is_empty() {
            out.push(raw, offset, false);
            offset += units(raw);
            continue;
        }
        let (start, original, map, count) = (out.units, out.text.len(), out.map.len(), pending.len());
        let mut last = 0;
        let mut base = offset;
        for m in marks {
            let prefix = &line[last..m.whole.start];
            out.push(prefix, base, false);
            base += units(prefix);
            let at = out.units;
            places.push((out.text.len(), m.label.is_empty()));
            if !m.label.is_empty() {
                out.push(m.label, base + m.prefix, false);
            }
            let end = base + units(&line[m.whole.clone()]);
            pending.push((
                at,
                Annotation {
                    name: m.kind.into(),
                    label: m.label.into(),
                    attrs: m.attrs,
                    range: projection.original(base) as i64..projection.original(end) as i64,
                    anchor: 0,
                },
            ));
            last = m.whole.end;
            base = end;
        }
        out.push(&line[last..], base, false);
        if out.text[original..].trim().is_empty() {
            out.text.truncate(original);
            out.map.truncate(map);
            out.units = start;
            for (entry, place) in pending[count..].iter_mut().zip(&mut places[count..]) {
                entry.0 = start;
                *place = (original, true);
            }
        } else if raw.ends_with('\n') {
            out.push("\n", offset + units(line), false);
        }
        offset += units(raw);
    }
    if !pending.is_empty() {
        for ((at, mark), (byte, silent)) in pending.iter_mut().zip(places) {
            let unit = if silent { stand(&out.text, byte, *at) } else { *at };
            mark.anchor = projection.original(Projection::lookup(&out.map, unit)) as i64;
        }
        projection.pending = pending;
        projection.install(out);
    }
}
