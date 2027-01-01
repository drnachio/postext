//! The source that a deletion takes with it, when the text that goes is not
//! one piece of the source: marks, atoms and line ends stand inside it.
use super::fragment::View;
use std::ops::Range;

/// The marks that open and close with the same characters.
const PAIRS: [&str; 6] = ["**", "__", "*", "_", "^", "~"];

/// Whether the marks left between deleted characters may go with them: only
/// space, marks that pair up among themselves, point index marks and the
/// backslashes that escaped a deleted character. Anything else stays.
fn paired<'a>(gaps: impl Iterator<Item = &'a str>) -> bool {
    let mut odd = 0u8;
    let mut open = 0i32;
    for gap in gaps {
        let mut rest = gap;
        while let Some(c) = rest.chars().next() {
            let len = if c.is_whitespace() {
                c.len_utf8()
            } else if let Some(n) = PAIRS.iter().position(|m| rest.starts_with(m)) {
                odd ^= 1 << n;
                PAIRS[n].len()
            } else if c == '`' {
                odd ^= 1 << PAIRS.len();
                1
            } else if c == '\\' {
                1
            } else if let Some(end) = rest.strip_prefix(":index{").and_then(|r| r.find(['{', '}', '\n']).map(|n| n + 7))
            {
                if !rest[end..].starts_with('}') {
                    return false;
                }
                end + 1
            } else if let Some(m) = [":smallcaps[", ":index[", "["].iter().find(|m| rest.starts_with(**m)) {
                open += 1;
                m.len()
            } else if c == ']' {
                open -= 1;
                closer(rest)
            } else {
                return false;
            };
            rest = &rest[len..];
        }
    }
    odd == 0 && open == 0
}
/// The length of a `]` with the address or the attributes after it.
fn closer(s: &str) -> usize {
    let end = |close: char, stop: &[char]| {
        let n = s[2..].find(|c| c == close || stop.contains(&c)).map(|n| n + 2)?;
        s[n..].starts_with(close).then(|| n + close.len_utf8())
    };
    match s.as_bytes().get(1) {
        Some(b'{') => end('}', &['{', '\n']),
        Some(b'(') => end(')', &['(', '\n']),
        _ => None,
    }
    .unwrap_or(1)
}
/// An entire paragraph replaced outside its lost bookmark. Consume
/// inline markup only when all gaps, including the outer pair, balance.
/// Block markers, attributes and unprinted text stay in the document.
pub(super) fn replacement(v: &View<'_>) -> Option<Range<usize>> {
    let source = v.original;
    let mut at = v.range.clone();
    if super::source::line_start(source, at.start) == at.start {
        at.start += super::source::marker(&super::source::text(&source[at.clone()]));
    }
    let mut cursor = at.start;
    let mut gaps = vec![];
    for i in 0..v.before.len() {
        let n = v.source(i)?;
        if n < cursor {
            return None;
        }
        if n > cursor {
            gaps.push(String::from_utf16_lossy(&source[cursor..n]));
        }
        cursor = n + 1;
    }
    if cursor > at.end {
        return None;
    }
    if cursor < at.end {
        gaps.push(String::from_utf16_lossy(&source[cursor..at.end]));
    }
    paired(gaps.iter().map(String::as_str)).then_some(at)
}

/// The pieces of the source that print `at`, in order. `None` when some of
/// the text has no source, or its order is not that of the source.
pub(super) fn pieces(v: &View<'_>, at: Range<usize>, typed: bool) -> Option<Vec<Range<usize>>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut i = at.start;
    while i < at.end {
        let (r, next) = if let Some((visible, source, true)) = v.whole(i) {
            // The marks that close and open beside a line end are not of it.
            let blank = |&c: &u16| matches!(c, 9 | 10 | 13 | 32 | 92);
            let text = &v.original[source.clone()];
            let start = source.start + text.iter().position(blank)?;
            let end = start + v.original[start..source.end].iter().take_while(|&c| blank(c)).count();
            (start..end, visible.end)
        } else if let Some((visible, source, _)) = v.whole(i) {
            // What the engine prints for an atom cannot be retyped, and
            // half of it cannot go.
            if typed || visible.start < at.start || visible.end > at.end {
                return None;
            }
            (source, visible.end)
        } else if let Some(n) = v.source(i) {
            let escaped = !v.code
                && v.original[v.range.start..n].iter().rev().take_while(|&&c| c == 92).count() % 2 == 1
                && (i == 0 || v.source(i - 1) != Some(n - 1));
            (n - usize::from(escaped)..n + 1, i + 1)
        } else if matches!(v.before[i], 9 | 10 | 32 | 45 | 0xad | 0x640 | 0x2010 | 0x2029) {
            // A space, a line end or a hyphen of the page.
            i += 1;
            continue;
        } else {
            return None;
        };
        match out.last_mut() {
            Some(last) if r.start < last.end => return None,
            Some(last) if r.start == last.end => last.end = r.end,
            _ => out.push(r),
        }
        i = next;
    }
    let gap = |a: &Range<usize>, b: &Range<usize>| String::from_utf16_lossy(&v.original[a.end..b.start]);
    let gaps: Vec<_> = out.windows(2).map(|w| gap(&w[0], &w[1])).collect();
    let (first, last) = (out.first()?.start, out.last()?.end);
    if !v.code && paired(gaps.iter().map(String::as_str)) {
        return Some(vec![Range { start: first, end: last }]);
    }
    let mut joined = vec![out[0].clone()];
    for (r, gap) in out[1..].iter().zip(&gaps) {
        match joined.last_mut() {
            Some(last) if gap.trim().is_empty() => last.end = r.end,
            _ => joined.push(r.clone()),
        }
    }
    Some(joined)
}

#[cfg(test)]
mod tests {
    use super::paired;
    #[test]
    fn only_whole_marks_go_with_the_text_between_them() {
        for gaps in
            [&["**", "**"][..], &["\n  "], &["[", "](https://x \"t\")"], &[":index{a=\"b\"}"], &[":smallcaps[", "]"]]
        {
            assert!(paired(gaps.iter().copied()), "{gaps:?}");
        }
        for gaps in [&["**"][..], &["](https://x)"], &["**", "*"], &["{.x}"], &[":index{a"]] {
            assert!(!paired(gaps.iter().copied()), "{gaps:?}");
        }
    }
}
