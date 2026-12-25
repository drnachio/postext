//! Bounded Myers differences. Compute on UTF-16 to preserve wire
//! coordinates. Widen unequal surrogate halves to the enclosing scalar.
use super::{CancellationToken, Result};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

const MAX_D: usize = 1200;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Hunk {
    pub a: usize,
    pub end: usize,
    pub b: usize,
    pub to: usize,
}
impl Hunk {
    fn push(self, out: &mut Vec<Hunk>) {
        if let Some(h) = out.last_mut()
            && h.end >= self.a
            && h.to >= self.b
        {
            h.end = h.end.max(self.end);
            h.to = h.to.max(self.to);
        } else {
            out.push(self);
        }
    }
    pub fn touches(self, start: usize, end: usize) -> bool {
        if self.a == self.end && start == end {
            return self.a == start;
        }
        self.a < end && start < self.end
    }
    pub fn reverse(self) -> Self {
        Self { a: self.b, end: self.to, b: self.a, to: self.end }
    }
}
pub(super) fn through(diff: &[Hunk], i: usize) -> usize {
    let n = diff.partition_point(|h| h.a < i || (h.a == i && h.a == h.end));
    let Some(h) = n.checked_sub(1).map(|p| &diff[p]) else {
        return i;
    };
    if i < h.end { h.b } else { h.to + (i - h.end) }
}
pub(in super::super) fn shortest<T: PartialEq>(
    a: &[T],
    b: &[T],
    cancel: &CancellationToken,
) -> Result<Option<Vec<Hunk>>> {
    if a.len().abs_diff(b.len()) > MAX_D {
        return Ok(None);
    }
    let limit = (a.len() + b.len()).min(MAX_D);
    let center = limit + 1;
    let mut furthest = vec![0usize; 2 * limit + 3];
    let mut history = Vec::new();
    for depth in 0..=limit {
        if depth % 16 == 0 {
            cancel.check()?;
        }
        // Odd and even diagonals alternate. Updating this frontier in
        // place cannot clobber a predecessor used later in this pass.
        let first = center - depth;
        let last = center + depth;
        for k in (first..=last).step_by(2) {
            let mut x = if k == first || (k != last && furthest[k - 1] < furthest[k + 1]) {
                furthest[k + 1]
            } else {
                furthest[k - 1] + 1
            };
            let mut y = x + center - k;
            while x < a.len() && y < b.len() && a[x] == b[y] {
                x += 1;
                y += 1;
            }
            furthest[k] = x;
            if x >= a.len() && y >= b.len() {
                return Ok(Some(trace(a.len(), b.len(), history)));
            }
        }
        history.push(furthest[first..=last].to_vec());
    }
    Ok(None)
}
fn trace(mut x: usize, mut y: usize, history: Vec<Vec<usize>>) -> Vec<Hunk> {
    let mut steps = Vec::with_capacity(history.len());
    for (d, prev) in history.into_iter().enumerate().rev() {
        let k = d + 1 + x - y;
        let insert = k == 0 || (k < 2 * d + 2 && prev[k - 2] < prev[k]);
        let px = prev[if insert { k } else { k - 2 }];
        let py = if insert { px + d - k } else { px + d + 2 - k };
        steps.push(Hunk { a: px, end: px + usize::from(!insert), b: py, to: py + usize::from(insert) });
        (x, y) = (px, py);
    }
    let mut hunks = vec![];
    for h in steps.into_iter().rev() {
        h.push(&mut hunks);
    }
    hunks
}
pub(super) fn word(c: char) -> bool {
    matches!(
        c.general_category_group(),
        GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark | GeneralCategoryGroup::Number
    )
}
pub(super) fn boundary(s: &[u16], i: usize) -> bool {
    i <= s.len() && (i == 0 || i == s.len() || !matches!(s[i], 0xdc00..=0xdfff))
}
// Retry on words, then lines, when a large replacement crosses the
// edit-distance budget. Bound the scratch index as well as the trace.
fn tokenize(s: &[u16], lines: bool) -> Option<Vec<usize>> {
    let mut offsets = vec![0];
    let mut prev = 0;
    let mut pos = 0;
    for c in char::decode_utf16(s.iter().copied()) {
        let c = c.ok()?;
        let kind = if lines {
            1
        } else if c.is_whitespace() {
            2
        } else if word(c) {
            3
        } else {
            0
        };
        if pos > 0 && (kind != prev || kind == 0) {
            if offsets.len() >= 250_000 {
                return None;
            }
            offsets.push(pos);
        }
        pos += c.len_utf16();
        prev = if lines && c == '\n' { 0 } else { kind };
    }
    offsets.push(pos);
    Some(offsets)
}
fn tokens(a: &[u16], b: &[u16], lines: bool, cancel: &CancellationToken) -> Result<Option<Vec<Hunk>>> {
    let Some(i) = tokenize(a, lines) else {
        return Ok(None);
    };
    let Some(j) = tokenize(b, lines) else {
        return Ok(None);
    };
    let aa: Vec<_> = i.windows(2).map(|w| &a[w[0]..w[1]]).collect();
    let bb: Vec<_> = j.windows(2).map(|w| &b[w[0]..w[1]]).collect();
    Ok(shortest(&aa, &bb, cancel)?
        .map(|v| v.into_iter().map(|h| Hunk { a: i[h.a], end: i[h.end], b: j[h.b], to: j[h.to] }).collect()))
}
pub(in super::super) fn difference(a: &[u16], b: &[u16], cancel: &CancellationToken) -> Result<Vec<Hunk>> {
    cancel.check()?;
    if a == b {
        return Ok(Vec::new());
    }
    let mut prefix = a.iter().zip(b).take_while(|(l, r)| l == r).count();
    while !boundary(a, prefix) || !boundary(b, prefix) {
        prefix -= 1;
    }
    let mut suffix = a[prefix..].iter().rev().zip(b[prefix..].iter().rev()).take_while(|(l, r)| l == r).count();
    while !boundary(a, a.len() - suffix) || !boundary(b, b.len() - suffix) {
        suffix -= 1;
    }
    let x = &a[prefix..a.len() - suffix];
    let y = &b[prefix..b.len() - suffix];
    let all = Hunk { a: prefix, end: prefix + x.len(), b: prefix, to: prefix + y.len() };
    if x.is_empty() || y.is_empty() {
        return Ok(vec![all]);
    }
    let mut inner = shortest(x, y, cancel)?;
    for lines in [false, true] {
        if inner.is_none() {
            inner = tokens(x, y, lines, cancel)?;
        }
    }
    let Some(changes) = inner else {
        return Ok(vec![all]);
    };
    let mut out = vec![];
    for h in changes {
        let mut h = Hunk { a: h.a + prefix, end: h.end + prefix, b: h.b + prefix, to: h.to + prefix };
        if !boundary(a, h.a) || !boundary(b, h.b) {
            if h.a == 0 || h.b == 0 {
                return Ok(vec![all]);
            }
            h.a -= 1;
            h.b -= 1;
        }
        if !boundary(a, h.end) || !boundary(b, h.to) {
            if h.end == a.len() || h.to == b.len() {
                return Ok(vec![all]);
            }
            h.end += 1;
            h.to += 1;
        }
        h.push(&mut out);
    }
    Ok(out)
}

/// A shared letter in corrections on opposite pages is a weaker
/// match than the same closing break in both versions. Compare
/// independent stretches, then return to the block's UTF-16 offsets.
pub(super) fn between_breaks(
    a: &[u16],
    b: &[u16],
    breaks: &[(usize, usize)],
    cancel: &CancellationToken,
) -> Result<Vec<Hunk>> {
    if breaks.is_empty() || a == b {
        return difference(a, b, cancel);
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    for &(x, y) in breaks.iter().chain(std::iter::once(&(a.len(), b.len()))) {
        cancel.check()?;
        for h in difference(&a[i..x], &b[j..y], cancel)? {
            out.push(Hunk { a: i + h.a, end: i + h.end, b: j + h.b, to: j + h.to });
        }
        i = x + 1;
        j = y + 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(a: &str, b: &str) {
        let x: Vec<_> = a.encode_utf16().collect();
        let y: Vec<_> = b.encode_utf16().collect();
        let delta = difference(&x, &y, &CancellationToken::new()).unwrap();
        let mut last = (0, 0);
        for h in delta {
            assert!(
                boundary(&x, h.a) && boundary(&x, h.end) && boundary(&y, h.b) && boundary(&y, h.to),
                "{a:?} {b:?} {h:?}"
            );
            assert_eq!(x[last.0..h.a], y[last.1..h.b]);
            last = (h.end, h.to);
        }
        assert_eq!(x[last.0..], y[last.1..]);
    }
    #[test]
    fn reconstructs_all_pairs_of_short_texts_at_scalar_boundaries() {
        let mut samples = vec![String::new()];
        for _ in 0..3 {
            samples = samples
                .into_iter()
                .flat_map(|s| ["", "a", "b", "🦉", "🦊", "𝄞", "𠦉"].into_iter().map(move |c| format!("{s}{c}")))
                .collect();
        }
        samples.sort();
        samples.dedup();
        for a in &samples {
            for b in &samples {
                check(a, b);
            }
        }
    }
    #[test]
    fn large_replacements_are_bounded_and_keep_common_words() {
        let a = "a".repeat(2200);
        let b = "b".repeat(2200);
        check(&format!("{a} kept {b}"), &format!("{b} kept {a}"));
        check(&"first\n".repeat(800), &"second\n".repeat(850));
    }
}
