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

fn scan(line: &str) -> Vec<Mark<'_>> {
    let mut marks = vec![];
    if !line.contains(":index") && !line.contains(":anchor{") && !line.contains("]{#") {
        return marks;
    }
    let mut pos = 0;
    let mut fuel = line.len().saturating_mul(32);
    while let Some(k) = line[pos..].find([':', '[', '\x60']) {
        pos += k;
        let s = &line[pos..];
        if s.starts_with('\x60')
            && let Some(i) = s[1..].find('\x60')
        {
            pos += i + 2;
            continue;
        }
        let prev = line[..pos].chars().next_back();
        if let Some(m) = read(s, pos, prev) {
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

pub(super) fn extract(projection: &mut Projection<'_>, fences: bool) {
    let mut out = Writer::default();
    let mut pending = Vec::new();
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
            for entry in &mut pending[count..] {
                entry.0 = start;
            }
        } else if raw.ends_with('\n') {
            out.push("\n", offset + units(line), false);
        }
        offset += units(raw);
    }
    if !pending.is_empty() {
        projection.pending = pending;
        projection.install(out);
    }
}
