//! A slanted face in a text box may have come from its design. Read
//! the literal run properties separately from source emphasis.
use super::super::{Record, Value};
use super::{B, Hunk, I, Plans, Result, View, array, diff, edit, invalid, number, parse, string};
use std::ops::Range;

/// The joined view reuses the first record. Subsequent ranges in
/// the map and in Word need independent offsets across continuations.
pub struct Part<'a> {
    pub before: usize,
    pub after: usize,
    pub raw: &'a Value,
    pub record: &'a Record,
}

const KNOWN: u8 = 4;
const LINK: u8 = 8;
const OFF: u8 = 16;

fn written(raw: &Value, before: &[u16], flags: &mut [u8]) -> Result<()> {
    if raw["formats"].is_null() {
        return Ok(());
    }
    let mut end = 0;
    for m in array(&raw["formats"])? {
        let start = number(&m["start"])?;
        let stop = number(&m["end"])?;
        if start < end || stop < start || !diff::boundary(before, start) || !diff::boundary(before, stop) {
            return Err(invalid("invalid fixed format range"));
        }
        let mut bits = parse(string(&m["flags"])?) & (B | I);
        if m["sourceItalic"].is_boolean() {
            bits |= KNOWN;
        }
        if m["href"].as_str().is_some_and(|s| !s.is_empty()) {
            bits |= LINK;
        }
        flags[start..stop].fill(bits);
        end = stop;
    }
    Ok(())
}

fn read(record: &Record, flags: &mut [u8]) -> Result<bool> {
    let mut slanted = false;
    for (a, b, f) in &record.runs {
        let mut bits = super::from_flags(f) & (B | I);
        if f.off & I != 0 {
            bits |= OFF;
        }
        if !f.style.is_empty() && !f.href.is_empty() {
            bits |= LINK;
        }
        let style =
            f.style.strip_suffix("Superscript").or_else(|| f.style.strip_suffix("Subscript")).unwrap_or(&f.style);
        slanted |= f.off & I == 0
            && matches!(style, "PostextFaceS" | "PostextFaceWS" | "PostextFaceSlant" | "PostextFaceWeightSlant");
        flags.get_mut(*a..*b).ok_or_else(|| invalid("invalid returned run range"))?.fill(bits);
    }
    Ok(slanted)
}

fn change(old: u8, new: u8, slanted: bool) -> (u8, u8) {
    let mut removed = old & !new & (B | I);
    let mut added = new & !old & (B | I);
    // A previous map can request emphasis but print roman. Absence of
    // w:i on its own cannot prove the user cleared it.
    if old & KNOWN == 0 && new & OFF == 0 {
        removed &= !I;
    }
    // A color or upright word that was already emphasized needs no
    // second pair of stars. A saved hyperlink can inherit its slant
    // explicitly when an office reader changes its style name.
    if old & KNOWN != 0 || (slanted && old & new & LINK != 0) {
        added &= !I;
    }
    (removed, added)
}

pub fn plan(v: &View<'_>, parts: &[Part<'_>], changes: &[Hunk], edits: &[Hunk], out: &mut Plans) -> Result<()> {
    let first = Part { before: 0, after: 0, raw: v.raw, record: &v.rec };
    let all = || std::iter::once(&first).chain(parts);
    if all().all(|p| p.raw["formats"].is_null() && p.record.runs.iter().all(|(_, _, f)| !f.italic && !f.bold)) {
        return Ok(());
    }
    let mut old = vec![0u8; v.before.len()];
    let mut now = vec![0u8; v.after().len()];
    let mut slanted = false;
    for (i, p) in all().enumerate() {
        let end = parts.get(i).map_or(old.len(), |q| q.before);
        written(p.raw, &v.before[p.before..end], &mut old[p.before..end])?;
        let to = parts.get(i).map_or(now.len(), |q| q.after);
        slanted |= read(p.record, &mut now[p.after..to])?;
    }

    let mut pending: Option<(Range<usize>, u8, u8)> = None;
    let mut cursor = 0;
    let mut spaces = 0;
    for (i, &before) in old.iter().enumerate() {
        while cursor < edits.len() && edits[cursor].end <= i {
            cursor += 1;
        }
        let gap = std::mem::take(&mut spaces);
        if edits.get(cursor).is_some_and(|h| h.a <= i) {
            continue;
        }
        let Some(n) = v.source(i) else { continue };
        let Some(&after) = now.get(diff::through(changes, i)) else { continue };
        if char::from_u32(u32::from(v.before[i])).is_some_and(char::is_whitespace) {
            spaces = gap + 1;
            continue;
        }
        let (remove, add) = change(before, after, slanted);
        if remove == 0 && add == 0 {
            continue;
        }
        if let Some((ref mut range, r, a)) = pending
            && (r, a) == (remove, add)
            && range.end + gap == n
            && v.original[range.end..n].iter().all(|&c| char::from_u32(u32::from(c)).is_some_and(char::is_whitespace))
        {
            range.end = n + 1;
            continue;
        }
        if let Some((range, r, a)) = pending.take() {
            out.edits.push(edit(v.original, range, r, a)?);
        }
        pending = Some((n..n + 1, remove, add));
    }
    if let Some((range, r, a)) = pending {
        out.edits.push(edit(v.original, range, r, a)?);
    }
    Ok(())
}
