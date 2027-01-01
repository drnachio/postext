//! Only the author's words in a printed citation can be corrected.
//! Match them once, within that cluster, and verify the resulting keys
//! with the same parser that produced the citation.
use super::super::{Citation, Issue};
use super::{Atom, ChangeKind, Edit, Hunk, OBJECT, Result, View, utf16};
use crate::citations::{cluster_item, csl::Cluster};
use std::ops::Range;

struct Part<'a> {
    key: &'a str,
    kind: &'static str,
    source: Range<usize>,
    visible: Range<usize>,
    literal: bool,
}

// A locator of 34 does not match 345. A prefix can have been capitalised
// at the start of the note. Don't fold the rest of the text.
fn unique(text: &str, part: &str) -> Option<Range<usize>> {
    let first = part.chars().next()?;
    let last = part.chars().last()?;
    let mut found = None;
    let mut capital = first.to_uppercase().collect::<String>();
    capital.push_str(&part[first.len_utf8()..]);
    let capital = (capital != part
        && capital.chars().next()?.len_utf16() == first.len_utf16()
        && first.to_uppercase().count() == 1)
        .then_some(capital.as_str());
    for candidate in std::iter::once(part).chain(capital) {
        for (start, _) in text.match_indices(candidate) {
            let end = start + candidate.len();
            if first.is_alphanumeric() && text[..start].chars().next_back().is_some_and(char::is_alphanumeric)
                || last.is_alphanumeric() && text[end..].chars().next().is_some_and(char::is_alphanumeric)
            {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let at = text[..start].encode_utf16().count();
            found = Some(at..at + candidate.encode_utf16().count());
        }
    }
    found
}

fn parts<'a>(raw: &str, printed: &str, cluster: &'a Cluster) -> Vec<Part<'a>> {
    let mut out = vec![];
    let mut offset = usize::from(raw.starts_with('['));
    let inside = &raw[offset..raw.len() - offset];
    for (item, piece) in cluster.items.iter().zip(inside.split(';')) {
        let start = offset;
        offset += piece.len() + 1;
        let Some((_, _, key, tail)) = cluster_item(piece) else {
            continue;
        };
        if key != item.id {
            continue;
        }
        let key_end = piece.len() - tail.len();
        let mut add = |kind, at: usize, written: &str, shown: &str| {
            if let Some(visible) = unique(printed, shown) {
                let left = raw[..start + at].encode_utf16().count();
                out.push(Part {
                    key: &item.id,
                    kind,
                    source: left..left + written.encode_utf16().count(),
                    visible,
                    literal: written == shown,
                });
            }
        };
        if !item.prefix.is_empty()
            && let Some(at) = piece[..key_end - key.len() - 1].rfind(&item.prefix)
        {
            add("prefix", at, &item.prefix, &item.prefix_runs().plain());
        }
        let mut from = key_end;
        if !item.locator.is_empty() {
            let written =
                if tail.contains(&item.locator) { item.locator.clone() } else { item.locator.replace('–', "--") };
            if let Some(pos) = tail.find(&written) {
                add("locator", key_end + pos, &written, &item.locator);
                from += pos + written.len();
            }
        }
        let suffix = item.suffix.trim_start_matches(',').trim_start();
        if !suffix.is_empty()
            && let Some(at) = piece[from..].find(suffix)
        {
            add("suffix", from + at, suffix, item.suffix_runs().plain().trim_start_matches(',').trim_start());
        }
    }
    out
}

fn rejected(atom: &Atom<'_>, before: &str, after: &str, keys: &str) -> Edit {
    let plain = |s: &str| s.replace('\u{fffc}', "").trim().to_owned();
    Edit {
        at: atom.source.clone(),
        kind: ChangeKind::Text,
        text: plain(after),
        issue: Some(Issue::Rejected("citation", plain(before))),
        citation: (!keys.is_empty()).then(|| Box::new(Citation { key: keys.to_owned(), part: None })),
    }
}

// Recover the original and returned span once for all edits to one
// printed citation. A change straddling a boundary stays with the
// general review code. A deleted citation is an ordinary whole atom.
pub(super) fn read(view: &View<'_>, changes: &[Hunk]) -> Result<Option<(usize, Vec<Edit>)>> {
    let first = changes[0];
    let Some(atom) = view
        .atom(first.a)
        .or_else(|| (first.a == first.end).then(|| view.atom(first.a.checked_sub(1)?)).flatten())
        .filter(|a| matches!(a.kind, "citation" | "citation-note"))
    else {
        return Ok(None);
    };
    let r = atom.visible.clone();
    if first.end > r.end || (first.a == r.start && first.end == r.end && first.b == first.to) {
        return Ok(None);
    }
    let count = changes.iter().take_while(|h| h.end <= r.end).count();
    let last = changes[count - 1];
    let Some(n0) = first.b.checked_sub(first.a - r.start) else { return Ok(None) };
    let n1 = last.to + (r.end - last.end);
    let Some(now) = view.after().get(n0..n1) else { return Ok(None) };
    let was = &view.before[r.clone()];
    if was == now
        || now.contains(&0x2029)
        || changes[..count]
            .iter()
            .any(|h| view.before[h.a..h.end].contains(&OBJECT) || view.after()[h.b..h.to].contains(&OBJECT))
    {
        return Ok(None);
    }
    let original = &view.original[atom.source.clone()];
    let raw = utf16(original)?;
    let printed = utf16(was)?;
    let Some(cluster) = Cluster::parse(&raw).filter(|_| raw.trim() == raw) else {
        return Ok(Some((count, vec![rejected(atom, &printed, &utf16(now)?, "")])));
    };
    let keys = cluster.items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>().join("; ");
    let mut edits = Vec::new();
    let mut generated = false;
    let placed = parts(&raw, &printed, &cluster);
    let mut groups = vec![vec![]; placed.len()];
    for h in &changes[..count] {
        let mut homes = placed
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible.start + r.start <= h.a && h.end <= p.visible.end + r.start);
        if let Some((i, _)) = homes.next()
            && homes.next().is_none()
        {
            groups[i].push(*h);
        } else {
            generated = true;
        }
    }
    for (part, own) in placed.into_iter().zip(groups).filter(|(_, group)| !group.is_empty()) {
        let info = || Some(Box::new(Citation { key: part.key.to_owned(), part: Some(part.kind) }));
        let offset = r.start + part.visible.start;
        let start = atom.source.start + part.source.start;
        let unsafe_part = !part.literal
            || own.iter().any(|h| {
                (h.a == offset && was[part.visible.start] != original[part.source.start])
                    || view.after()[h.b..h.to].iter().any(|&u| u < 128 && b"[]@;\\*_`^~\r\n".contains(&(u as u8)))
            });
        if unsafe_part {
            let mut shown = was[part.visible.clone()].to_vec();
            for h in own.iter().rev() {
                shown.splice(h.a - offset..h.end - offset, view.after()[h.b..h.to].iter().copied());
            }
            edits.push(Edit {
                at: start..start + part.source.len(),
                text: utf16(&shown)?,
                kind: ChangeKind::Text,
                issue: Some(Issue::Rejected("citation-part", utf16(&was[part.visible])?)),
                citation: info(),
            });
        } else {
            for h in own {
                edits.push(Edit {
                    at: start + (h.a - offset)..start + (h.end - offset),
                    text: utf16(&view.after()[h.b..h.to])?,
                    kind: ChangeKind::Text,
                    issue: None,
                    citation: info(),
                });
            }
        }
    }
    edits.sort_by_key(|e| e.at.start);
    let mut corrected = original.to_vec();
    for e in edits.iter().rev().filter(|e| e.issue.is_none()) {
        corrected.splice(e.at.start - atom.source.start..e.at.end - atom.source.start, e.text.encode_utf16());
    }
    let consistent = Cluster::parse(&utf16(&corrected)?)
        .is_some_and(|read| read.items.iter().map(|c| &c.id).eq(cluster.items.iter().map(|c| &c.id)));
    if !consistent {
        edits.clear();
        generated = true;
    }
    if generated {
        edits.push(rejected(atom, &printed, &utf16(now)?, &keys));
    }
    Ok(Some((count, edits)))
}
