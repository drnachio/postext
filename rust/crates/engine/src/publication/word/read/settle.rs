//! A text read from an editor that writes every style on the runs and types
//! out the capitals of a style, set back to what a review compares. The map
//! written again tells how each character looked in the file as written.
//! Where the two looks agree, a character keeps the marks its Markdown gave
//! it. Where they differ, the difference is the edit.
use super::{
    CancellationToken, Flags, Record, Result, Value, look,
    review::{Hunk, difference, marked},
};
use std::sync::Arc;

pub(super) struct Policy {
    /// The editor has no mark for capitals and types them out.
    pub typed_capitals: bool,
    /// The editor keeps no code, so none counts as changed.
    pub code_lost: bool,
    /// Another writer set the file. Its styles, breaks and capitals are its
    /// own: only what differs from them within a passage is an edit.
    pub other_writer: bool,
}
fn upper(unit: u16) -> u16 {
    one(unit, |c| c.to_uppercase().collect())
}
fn lower(unit: u16) -> u16 {
    one(unit, |c| c.to_lowercase().collect())
}
fn blank(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 13 | 32 | 0xa0 | 0x2000..=0x200b | 0x2028 | 0x2029 | 0x202f | 0x2060 | 0x3000)
}
/// Another case of one unit, when it is one unit too.
fn one(unit: u16, change: impl Fn(char) -> String) -> u16 {
    let Some(c) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let text = change(c);
    let mut units = text.encode_utf16();
    match (units.next(), units.next()) {
        (Some(v), None) => v,
        _ => unit,
    }
}
fn spread(record: &Record) -> Vec<u8> {
    let mut out = vec![0; record.units];
    for &(a, b, look) in &record.looks {
        out[a..b].fill(look);
    }
    out
}
/// The marks that the Markdown gives to each character of a fragment.
pub(super) fn formats(raw: &Value, units: usize) -> Vec<u8> {
    let mut out = vec![0; units];
    for m in raw["formats"].as_array().into_iter().flatten() {
        let at = |key: &str| m[key].as_u64().and_then(|n| usize::try_from(n).ok());
        if let (Some(a), Some(b)) = (at("start"), at("end"))
            && let Some(part) = out.get_mut(a..b)
        {
            part.fill(marked(m["flags"].as_str().unwrap_or_default()));
        }
    }
    out
}
fn flags(marks: u8, href: Arc<str>) -> Flags {
    Flags {
        bold: marks & look::BOLD != 0,
        italic: marks & look::ITALIC != 0,
        small_caps: marks & look::SMALL_CAPS != 0,
        script: if marks & look::RAISED != 0 {
            "sup".into()
        } else if marks & look::LOWERED != 0 {
            "sub".into()
        } else {
            String::new()
        },
        style: if marks & look::CODE != 0 { "PostextCodeChar".into() } else { String::new() },
        href,
        ..Flags::default()
    }
}

/// Two writers can set other spaces, or none, where a line breaks or a list
/// opens. Such a place takes the spaces of this writer, and a letter typed
/// out as two capitals comes back as one.
fn respace(old: &[u16], new: &[u16], now: &mut Record, hunks: &[Hunk], policy: &Policy) -> Result<bool> {
    let spaces = |h: &Hunk| old[h.a..h.end].iter().chain(&new[h.b..h.to]).all(|&u| blank(u));
    // One small letter can take two capitals, as `ß` and `ῳ` do.
    let capitals = |h: &Hunk| {
        let text = |list: &[u16]| String::from_utf16_lossy(list);
        h.end > h.a && h.to - h.b > h.end - h.a && text(&old[h.a..h.end]).to_uppercase() == text(&new[h.b..h.to])
    };
    let writers = |h: &&Hunk| policy.other_writer && spaces(h) || policy.typed_capitals && capitals(h);
    let hunks: Vec<_> = hunks.iter().filter(writers).collect();
    if hunks.is_empty() {
        return Ok(false);
    }
    // Where each place between two units goes.
    let mut to = Vec::with_capacity(new.len() + 1);
    let mut text = Vec::with_capacity(new.len());
    let mut at = 0;
    for h in hunks {
        to.extend((at..h.b).map(|i| text.len() + i - at));
        text.extend_from_slice(&new[at..h.b]);
        to.extend((h.b..h.to).map(|_| text.len()));
        text.extend_from_slice(&old[h.a..h.end]);
        at = h.to;
    }
    to.extend((at..=new.len()).map(|i| text.len() + i - at));
    text.extend_from_slice(&new[at..]);
    now.text = super::review::utf16(&text)?;
    now.units = text.len();
    let place = |a: &mut usize, b: &mut usize| {
        // What ends before new spaces does not take them.
        *b = if *b > *a { to[*b - 1] + 1 } else { to[*b] }.min(text.len());
        *a = to[*a];
        *b = (*b).max(*a);
    };
    now.runs.iter_mut().for_each(|(a, b, _)| place(a, b));
    now.looks.iter_mut().for_each(|(a, b, _)| place(a, b));
    now.tracked.iter_mut().for_each(|(a, b)| place(a, b));
    now.comments.iter_mut().for_each(|(_, a, b)| place(a, b));
    now.equations = std::mem::take(&mut now.equations).into_iter().map(|(i, eq)| (to[i], eq)).collect();
    Ok(true)
}

/// `raw` is the fragment, `own` the same text as the writer set it and
/// `now` as it came back.
pub(super) fn record(
    raw: &Value,
    own: &Record,
    now: &mut Record,
    policy: &Policy,
    cancel: &CancellationToken,
) -> Result<()> {
    if raw["text"].as_str() != Some(own.text.as_str()) {
        return Ok(());
    }
    let old: Vec<u16> = own.text.encode_utf16().collect();
    let mut new: Vec<u16> = now.text.encode_utf16().collect();
    let was = spread(own);
    let formats = formats(raw, old.len());
    let capital = |i: usize| was[i] & look::CAPITALS != 0;
    let capitals = policy.typed_capitals && (0..old.len()).any(capital);
    let written: Vec<_> =
        old.iter().enumerate().map(|(i, &u)| if capitals && capital(i) { upper(u) } else { u }).collect();
    // Two writers can break a line where the other sets a space, and type
    // out the capitals of a style.
    let small = |text: &[u16]| text.iter().any(|&u| u != upper(u));
    let one_case = policy.other_writer && small(&old) != small(&new);
    let fold = |list: &[u16]| -> Vec<u16> {
        let same = |u| match u {
            _ if blank(u) => 32,
            // A capital sigma is both small ones.
            0x3c2 if one_case => 0x3c3,
            _ if one_case => lower(u),
            _ => u,
        };
        list.iter().map(|&u| if policy.other_writer { same(u) } else { u }).collect()
    };
    let mut hunks = difference(&fold(&written), &fold(&new), cancel)?;
    if (policy.other_writer || capitals) && respace(&old, &new, now, &hunks, policy)? {
        new = now.text.encode_utf16().collect();
        hunks = difference(&fold(&written), &fold(&new), cancel)?;
    }
    let mut is = spread(now);
    let ends = Hunk { a: old.len(), end: old.len(), b: new.len(), to: new.len() };
    if policy.other_writer {
        // A mark that differs on every character is the style of one of them.
        let (mut every, mut any) = (look::MARKS, false);
        let (mut i, mut j) = (0, 0);
        for h in hunks.iter().chain([&ends]) {
            for (i, j) in (i..h.a).zip(j..h.b).filter(|p| !blank(old[p.0])) {
                every &= was[i] ^ is[j];
                any = true;
            }
            (i, j) = (h.end, h.to);
        }
        if any {
            is.iter_mut().for_each(|look| *look ^= every);
        }
    }
    let mut marks = vec![0u8; new.len()];
    let mut equal = Vec::new();
    // The marks of the character at `j` against the one written at `i`: the
    // same one, or the one beside a text typed in.
    let mut settle = |new: &mut [u16], i: usize, j: usize, same: bool| {
        let (was, is, given) = (was[i] & look::MARKS, is[j] & look::MARKS, formats[i]);
        let style = was & !given;
        marks[j] = is & !style | if same { !is & !was & given } else { 0 };
        if policy.code_lost && same {
            marks[j] = marks[j] & !look::CODE | given & look::CODE;
        }
        if policy.other_writer && same {
            if blank(old[i]) {
                marks[j] = given;
            }
            new[j] = old[i];
        }
        if capitals && capital(i) {
            new[j] = if same { old[i] } else { lower(new[j]) };
        }
    };
    let (mut i, mut j) = (0, 0);
    for h in hunks.into_iter().chain([ends]) {
        while i < h.a && j < h.b {
            settle(&mut new, i, j, true);
            equal.push((i, j));
            i += 1;
            j += 1;
        }
        let beside = h.a.checked_sub(1).unwrap_or(h.end.min(old.len().saturating_sub(1)));
        if h.b < h.to && !old.is_empty() {
            let typed = new[h.b];
            for k in h.b..h.to {
                settle(&mut new, beside, k, false);
            }
            // A capital first where the text it replaces had one.
            if capitals && capital(beside) && h.end > h.a && old[h.a] != lower(old[h.a]) {
                new[h.b] = typed;
            }
        }
        (i, j) = (h.end, h.to);
    }
    let mut links = vec![None; new.len()];
    for (a, b, f) in &now.runs {
        if !f.href.is_empty() {
            links[*a..*b].fill(Some(f.href.clone()));
        }
    }
    now.runs.clear();
    let mut start = 0;
    for end in 1..=new.len() {
        if end == new.len() || marks[end] != marks[start] || links[end] != links[start] {
            now.runs.push((start, end, flags(marks[start], links[start].clone().unwrap_or_default())));
            start = end;
        }
    }
    now.text = super::review::utf16(&new)?;
    // An editor writes an equation in its own way. The same reading of it
    // is no edit.
    for (i, j) in equal {
        if let (Some((was, proof)), Some((is, now))) = (own.equations.get(&i), now.equations.get_mut(&j))
            && was == is
        {
            now.clone_from(proof);
        }
    }
    Ok(())
}
