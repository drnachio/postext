//! Inline review changes. Only remove markup when its matching pair
//! surrounds the entire selection. Leave ambiguous partial styles intact.
pub(super) mod fixed;
use super::super::Flags;
use super::{
    ChangeKind, Diagnostic, Edit, Plans, Result, array,
    diff::{self, Hunk},
    fragment::View,
    invalid, number, string, utf16,
};
use crate::publication::word::dress::undressed;
use std::ops::Range;

const B: u8 = 1;
const I: u8 = 2;
const CAPS: u8 = 4;
const SUP: u8 = 8;
const SUB: u8 = 16;
const CODE: u8 = 32;
const MARKS: [(u8, &str, &str); 8] = [
    (B, "**", "**"),
    (B, "__", "__"),
    (I, "*", "*"),
    (I, "_", "_"),
    (CAPS, ":smallcaps[", "]"),
    (SUP, "^", "^"),
    (SUB, "~", "~"),
    (CODE, "\x60", "\x60"),
];
fn adjacent(s: &[u16], r: &Range<usize>, open: &str, close: &str) -> bool {
    r.start >= open.len()
        && r.end + close.len() <= s.len()
        && s[r.start - open.len()..r.start].iter().copied().eq(open.encode_utf16())
        && s[r.end..r.end + close.len()].iter().copied().eq(close.encode_utf16())
        && (r.start == open.len() || s[r.start - open.len() - 1] != b'\\' as u16)
}
pub(super) fn enclosing(s: &[u16], mut r: Range<usize>) -> Range<usize> {
    while let Some((_, l, h)) = MARKS.iter().find(|(_, l, h)| adjacent(s, &r, l, h)) {
        r.start -= l.len();
        r.end += h.len();
    }
    r
}
fn from_flags(f: &Flags) -> u8 {
    let mut bits = 0;
    if f.bold {
        bits |= B;
    }
    if f.italic {
        bits |= I;
    }
    if f.small_caps {
        bits |= CAPS;
    }
    if f.script == "sup" {
        bits |= SUP;
    }
    if f.script == "sub" {
        bits |= SUB;
    }
    if f.mono || undressed(&f.style) == "PostextCodeChar" {
        bits |= CODE;
    }
    bits
}
/// Markdown with the marks of its run around it.
pub(super) fn wrap(text: &str, f: &Flags) -> String {
    let core = text.trim();
    let marks = from_flags(f);
    if core.is_empty() || marks == 0 && f.href.is_empty() {
        return text.into();
    }
    let mut out = core.to_owned();
    let mut added = marks;
    for &(bit, l, r) in MARKS.iter().rev() {
        // Of the two spellings of a mark, the first.
        if added & bit != 0 && !matches!(l, "_" | "__") {
            added &= !bit;
            out = format!("{l}{out}{r}");
        }
    }
    if !f.href.is_empty() {
        out = format!("[{out}]({})", crate::publication::literal::url(&f.href));
    }
    let lead = text.len() - text.trim_start().len();
    format!("{}{out}{}", &text[..lead], &text[lead + core.len()..])
}
/// The marks that a string of the map names, as bits.
pub(in super::super) fn parse(s: &str) -> u8 {
    s.bytes().fold(0, |v, c| {
        v | match c {
            b'b' => B,
            b'i' => I,
            b'c' => CAPS,
            b'p' => SUP,
            b's' => SUB,
            b'k' => CODE,
            _ => 0,
        }
    })
}
fn edit(s: &[u16], mut at: Range<usize>, before: u8, after: u8) -> Result<Edit> {
    let mut text = utf16(&s[at.clone()])?;
    let mut removed = before & !after;
    while removed != 0 {
        if let Some((bit, l, r)) = MARKS.iter().find(|(bit, l, r)| removed & bit != 0 && adjacent(s, &at, l, r)) {
            removed &= !bit;
            at.start -= l.len();
            at.end += r.len();
        } else {
            return Ok(Edit {
                at: at.clone(),
                text,
                kind: ChangeKind::Format,
                citation: None,
                issue: Some(super::Issue::Rejected("format-partial", utf16(&s[at])?)),
            });
        }
    }
    let mut added = after & !before;
    for &(bit, l, r) in &MARKS {
        if added & bit != 0 {
            added &= !bit;
            text = format!("{l}{text}{r}");
        }
    }
    Ok(Edit { at, text, kind: ChangeKind::Format, citation: None, issue: None })
}
pub(super) fn plan(
    v: &View<'_>,
    changes: &[Hunk],
    edits: &[Hunk],
    out: &mut Plans,
    _diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    if v.raw["formats"].is_null() && v.rec.runs.iter().all(|(_, _, f)| from_flags(f) == 0) {
        return Ok(());
    }
    let mut old = vec![0u8; v.before.len()];
    let mut end = 0;
    if !v.raw["formats"].is_null() {
        for m in array(&v.raw["formats"])? {
            let lo = number(&m["start"])?;
            let hi = number(&m["end"])?;
            if lo < end || hi < lo || !diff::boundary(&v.before, lo) || !diff::boundary(&v.before, hi) {
                return Err(invalid("invalid format range"));
            }
            end = hi;
            old[lo..hi].fill(parse(string(&m["flags"])?));
        }
    }
    let mut now = vec![0u8; v.after().len()];
    for (s, e, f) in &v.rec.runs {
        now[*s..*e].fill(from_flags(f));
    }
    if old == now {
        return Ok(());
    }
    // Extending a style through the closing or opening delimiter of
    // its neighbour consumes that delimiter. The adjacent character
    // must keep its style on both sides of the comparison.
    let revise = |at: Range<usize>, a: u8, b: u8, first: usize| -> Result<Edit> {
        let added = b & !a;
        if added.is_power_of_two() && a & !b == 0 {
            let keeps = |i: usize| {
                old.get(i).is_some_and(|&was| was & added != 0)
                    && now.get(diff::through(changes, i)).is_some_and(|&is| is & added != 0)
            };
            let next = first + at.len();
            for &(bit, open, close) in &MARKS {
                if bit != added {
                    continue;
                }
                let left = first > 0
                    && keeps(first - 1)
                    && v.source(first - 1).is_some_and(|pos| {
                        pos + 1 + close.len() == at.start
                            && v.original[pos + 1..at.start].iter().copied().eq(close.encode_utf16())
                    });
                let right = keeps(next)
                    && v.source(next).is_some_and(|pos| {
                        pos == at.end + open.len() && v.original[at.end..pos].iter().copied().eq(open.encode_utf16())
                    });
                if left || right {
                    let text = format!(
                        "{}{}{}",
                        if left { "" } else { open },
                        utf16(&v.original[at.clone()])?,
                        if right { "" } else { close }
                    );
                    let at = (at.start - usize::from(left) * close.len())..(at.end + usize::from(right) * open.len());
                    return Ok(Edit { at, text, kind: ChangeKind::Format, citation: None, issue: None });
                }
            }
        }
        edit(v.original, at, a, b)
    };
    let mut current: Option<(Range<usize>, u8, u8, usize)> = None;
    let mut change = 0;
    for (i, &before) in old.iter().enumerate() {
        while change < edits.len() && edits[change].end <= i {
            change += 1;
        }
        if edits.get(change).is_some_and(|h| h.a <= i) {
            continue;
        }
        let Some(n) = v.source(i) else {
            continue;
        };
        let j = diff::through(changes, i);
        let Some(&after) = now.get(j) else {
            continue;
        };
        if before == after {
            continue;
        }
        if let Some((ref mut r, a, b, first)) = current
            && first + r.len() == i
            && a == before
            && b == after
            && r.end == n
        {
            r.end += 1;
            continue;
        }
        if let Some((r, a, b, first)) = current.take() {
            out.edits.push(revise(r, a, b, first)?);
        }
        current = Some((n..n + 1, before, after, i));
    }
    if let Some((r, a, b, first)) = current {
        out.edits.push(revise(r, a, b, first)?);
    }
    Ok(())
}
