//! Some preview facsimiles projected several independent design labels onto
//! the start of the same title. A matching letter inside a wrong projection
//! is insufficient evidence for applying a user's edit there.
use super::{CancellationToken, Result, Value, array, invalid, number, string};
use std::collections::{BTreeMap, BTreeSet};

/// Inspect the embedded projection before missing bookmarks are filtered.
/// Each row is an independent claimant. Retain the original fragment ids so
/// changing bookmark order cannot turn a protected row into editable text.
pub(super) fn protected<'a>(fragments: &'a [Value], cancel: &CancellationToken) -> Result<BTreeSet<&'a str>> {
    let mut groups = BTreeMap::<(usize, &str), Vec<&Value>>::new();
    for f in fragments {
        cancel.check()?;
        if f["target"]["kind"] != "markdown"
            || !matches!(
                f["role"].as_str(),
                Some("heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6")
            )
        {
            continue;
        }
        let Some(block) = f["block"].as_str().filter(|s| !s.is_empty()) else { continue };
        groups.entry((number(&f["target"]["chapter"])?, block)).or_default().push(f);
    }
    let mut blocked = BTreeSet::new();
    for group in groups.values() {
        cancel.check()?;
        if group.len() == 1 && !string(&group[0]["text"])?.contains('\n') {
            continue;
        }
        if overlaps(group)? {
            for f in group {
                blocked.insert(string(&f["id"])?);
            }
        }
    }
    Ok(blocked)
}

/// Work per encoded run, splitting at painted row boundaries. Repeated
/// units on the same row can belong to a substitution. Disjoint fields
/// can appear in either source order, including across page breaks.
fn overlaps(group: &[&Value]) -> Result<bool> {
    let mut claims = Vec::new();
    let mut row = 0;
    for f in group {
        let mut text = string(&f["text"])?.encode_utf16();
        let runs = array(&f["m"])?;
        if !runs.len().is_multiple_of(2) {
            return Err(invalid("incomplete review run"));
        }
        for pair in runs.as_chunks::<2>().0 {
            let count = number(&pair[1])?;
            let first = if pair[0] == -1 { None } else { Some(number(&pair[0])?) };
            let mut start = 0;
            for k in 0..count {
                let c = text.next().ok_or_else(|| invalid("review run exceeds visible text"))?;
                if c == 10 || k + 1 == count {
                    let end = if c == 10 { k } else { k + 1 };
                    if let Some(first) = first
                        && start < end
                    {
                        let last = first.checked_add(end).ok_or_else(|| invalid("invalid source offset"))?;
                        claims.push((first + start, last, row));
                    }
                    if c == 10 {
                        row += 1;
                    }
                    start = k + 1;
                }
            }
        }
        row += 1;
    }
    claims.sort_unstable();
    let mut edge = 0;
    let mut owner = 0;
    for (start, end, row) in claims {
        if start < edge && owner != row {
            return Ok(true);
        }
        if end > edge {
            edge = end;
            owner = row;
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_run_per_claim_agrees_with_a_unit_by_unit_intersection() {
        for a in 0..6 {
            for b in 0..6 {
                for n in 1..5 {
                    for m in 1..5 {
                        let left = json!({"text":"x".repeat(n),"m":[a,n]});
                        let right = json!({"text":"y".repeat(m),"m":[b,m]});
                        let shared = (a..a + n).any(|unit| (b..b + m).contains(&unit));
                        assert_eq!(overlaps(&[&left, &right]).unwrap(), shared);
                        assert_eq!(overlaps(&[&right, &left]).unwrap(), shared);
                    }
                }
            }
        }
    }

    #[test]
    fn compare_claims_in_utf16_and_keep_same_line_substitutions() {
        for (text, map, blocked) in [
            ("🦉\nx", json!([42, 2, -1, 1, 43, 1]), true),
            ("🦉\nx", json!([42, 2, -1, 1, 44, 1]), false),
            ("xy\na", json!([4, 3, 5, 1]), true),
            ("xy\na", json!([4, 4]), false),
            ("xy", json!([4, 1, 4, 1]), false),
            ("xy\nz", json!([-1, 4]), false),
        ] {
            let f = json!({"id":"0","target":{"kind":"markdown","chapter":0},"block":"c0:b0","role":"heading1","text":text,"m":map});
            assert_eq!(protected(std::slice::from_ref(&f), &CancellationToken::new()).unwrap().contains("0"), blocked);
            let mut other = f;
            other["role"] = "body".into();
            assert!(protected(&[other], &CancellationToken::new()).unwrap().is_empty());
        }
    }
}
