//! Where each printed character of a line comes from.
use super::Map as Tree;
use crate::{tree::value::Value, utf16::Utf16 as _};

/// The words of a segment. Those of a label stand for its mark.
pub(super) fn shown(seg: &Value) -> String {
    let words: String = seg["chip"].list("runs").iter().filter_map(|r| r["text"].as_str()).collect();
    if words.is_empty() { seg["text"].as_str().unwrap_or_default().to_owned() } else { words }
}

/// What a segment stands for as a whole, if it does.
pub(super) fn atom(seg: &Value) -> Option<&'static str> {
    if !seg["refResourceId"].is_null() || seg.yes("refAnchor") {
        Some("ref")
    } else if !seg["footnoteId"].is_null() {
        Some("footnote")
    } else if seg["kind"] == "math" {
        Some("math")
    } else if seg["kind"] == "score" {
        Some("score")
    } else if seg["kind"] == "swatch" {
        Some("swatch")
    } else if seg["chip"].is_object() {
        Some("chip")
    } else if !seg["tab"].is_null() || seg.yes("labelTab") {
        Some("tab")
    } else {
        None
    }
}

/// The characters of its block that a segment stands for.
fn plain(seg: &Value, drop_last: bool, drop_first: bool) -> usize {
    if seg.yes("refContinues") || seg.yes("inserted") || !seg["leader"].is_null() {
        return 0;
    }
    if !seg["refResourceId"].is_null() || !seg["footnoteId"].is_null() || seg["kind"] == "swatch" {
        return 1;
    }
    let text = seg["text"].as_str().unwrap_or_default();
    let added = seg["kashida"].as_array().map_or(0, Vec::len)
        + usize::from(drop_first && text.starts_with('-'))
        + usize::from(drop_last && text.ends_with('-'));
    text.utf16_len().saturating_sub(added)
}

fn mapped(block: &Value, at: usize) -> i64 {
    let lead = block["plainPrefixLen"].as_u64().unwrap_or(0) as usize;
    let Some(at) = at.checked_sub(lead) else { return -1 };
    match &block["sourceMap"] {
        Value::Places(list) => list.get(at).map_or(-1, |n| i64::from(*n)),
        other => other[at].as_f64().map_or(-1, |n| n as i64),
    }
}

/// The characters of the text of a block, in the places of the block.
pub(super) fn letters(block: &Value, from: usize, to: usize, len: usize) -> Vec<i64> {
    (0..len).map(|i| if from + i < to { mapped(block, from + i) } else { -1 }).collect()
}

/// The place in the source of each character of a line, or -1 for what the
/// layout adds.
pub(super) fn line(block: &Value, line: &Value) -> Vec<i64> {
    let parts = line.list("segments");
    let total = if parts.is_empty() { line["text"].as_str().map_or(0, |t| t.utf16_len()) } else { 0 };
    let Some(first) = line["plainStart"].as_u64().map(|n| n as usize) else {
        return vec![-1; total + parts.iter().map(|s| shown(s).utf16_len()).sum::<usize>()];
    };
    let repeated = line.yes("repeatedHyphen");
    let added = line.yes("hyphenated") && !line.yes("hardHyphen");
    // What the line leaves out, such as a soft hyphen of the author.
    let gone: Vec<usize> = line.list("unprinted").iter().filter_map(|n| Some(n.as_u64()? as usize)).collect();
    let mut at = first;
    let mut map = vec![];
    for (i, seg) in parts.iter().enumerate() {
        let words = shown(seg);
        let units: Vec<u16> = words.encode_utf16().collect();
        let count = plain(seg, added && i + 1 == parts.len(), repeated && i == 0);
        let kind = atom(seg).filter(|k| *k != "tab");
        let from = map.len();
        map.resize(from + units.len(), -1);
        if count == 0 {
            continue;
        }
        if kind.is_some() {
            while gone.contains(&(at - first)) {
                at += 1;
            }
            let start = mapped(block, at);
            let own = seg["chip"].list("sourceOffsets");
            for (k, to) in map[from..].iter_mut().enumerate() {
                let by = own.get(k).filter(|_| own.len() == units.len() && start >= 0).and_then(Value::as_f64);
                *to = start + by.unwrap_or(0.) as i64;
            }
            at += count;
            continue;
        }
        let own = |k: usize| {
            seg.list("kashida").iter().any(|n| *n == k)
                || k == 0 && i == 0 && repeated && words.starts_with('-')
                || k + 1 == units.len() && i + 1 == parts.len() && added && words.ends_with('-')
        };
        let mut left = count;
        for k in (0..units.len()).filter(|k| !own(*k)) {
            if left == 0 {
                break;
            }
            while gone.contains(&(at - first)) {
                at += 1;
            }
            map[from + k] = mapped(block, at);
            at += 1;
            left -= 1;
        }
    }
    if parts.is_empty() {
        let end = line["plainEnd"].as_u64().map_or(usize::MAX, |n| n as usize);
        let (skip, last) = (usize::from(repeated), total.saturating_sub(usize::from(added)));
        map = (0..total)
            .map(|i| if i < skip || i >= last || at + i - skip >= end { -1 } else { mapped(block, at + i - skip) })
            .collect();
    }
    map
}

fn letter(u: Option<&u16>) -> char {
    u.and_then(|u| char::from_u32((*u).into())).unwrap_or('\u{fffd}')
}

fn fold(u: Option<&u16>) -> char {
    let c = letter(u);
    c.to_lowercase().next().unwrap_or(c)
}

fn group(source: &[u16], at: usize, open: char, close: char) -> usize {
    if letter(source.get(at)) != open {
        return at;
    }
    source[at..].iter().position(|u| letter(Some(u)) == close).map_or(at, |n| at + n + 1)
}

/// Where the markup that opens at `at` ends.
fn construct(source: &[u16], at: usize, kind: &str) -> Option<usize> {
    let is = |i: usize, c: char| letter(source.get(i)) == c;
    match kind {
        "math" => {
            let run = |i: usize| (0..2).take_while(|n| is(i + n, '$')).count();
            let open = Some(run(at)).filter(|n| *n > 0)?;
            let close = source[at + open..].iter().position(|u| letter(Some(u)) == '$').filter(|n| *n > 0)?;
            let close = at + open + close;
            Some(close + run(close))
        }
        "footnote" => {
            if !is(at, '[') || !is(at + 1, '^') {
                return None;
            }
            let end = source[at..].iter().position(|u| matches!(letter(Some(u)), ']' | ' ' | '\n'))?;
            (end > 2 && is(at + end, ']')).then_some(at + end + 1)
        }
        _ => {
            if !is(at, ':') || !letter(source.get(at + 1)).is_ascii_alphabetic() {
                return None;
            }
            let word = |u: &u16| letter(Some(u)).is_ascii_alphanumeric() || matches!(letter(Some(u)), '-' | '_');
            let name = at + 1 + source[at + 1..].iter().take_while(|u| word(u)).count();
            Some(group(source, group(source, name, '[', ']'), '{', '}'))
        }
    }
}

/// Words that stand for a construct of the source: their first unit, how
/// many they are, and what they stand for.
pub(super) type Atom = (usize, usize, &'static str);

/// The place in `source` of each character of a text printed from it. The
/// marks are passed over, and what the layout adds has none.
pub(super) fn align(painted: &[u16], source: &str, atoms: &[Atom]) -> Vec<i64> {
    let source: Vec<u16> = source.encode_utf16().collect();
    let mut out = vec![-1; painted.len()];
    let (mut i, mut j) = (0, 0);
    while i < painted.len() && j < source.len() {
        if let Some(&(_, len, kind)) = atoms.iter().find(|a| a.0 == i && a.1 > 0) {
            let near = (j..source.len()).take(32).find_map(|k| Some((k, construct(&source, k, kind)?)));
            if let Some((start, end)) = near {
                let last = painted.len().min(i + len);
                out[i..last].fill(start as i64);
                j = end;
            }
            i += len;
            continue;
        }
        let blank = letter(painted.get(i)).is_whitespace();
        let c = fold(painted.get(i));
        let reach = if blank { 8 } else { 16 };
        let same = |k: &usize| if blank { letter(source.get(*k)).is_whitespace() } else { fold(source.get(*k)) == c };
        if let Some(k) = (j..source.len()).take(reach).find(same) {
            out[i] = k as i64;
            j = k + 1;
            if blank && !painted.get(i + 1).is_some_and(|u| letter(Some(u)).is_whitespace()) {
                while j < source.len() && letter(source.get(j)).is_whitespace() {
                    j += 1;
                }
            }
        }
        i += 1;
    }
    out
}
