//! Optimal string alignment on UTF-16 code units, with the same
//! transposition and tie rules as config warnings in the public API.
//! Only calculate the narrow band that can yield a useful suggestion.

use crate::utf16::Utf16 as _;

fn distance(a: &[u16], b: &[u16], max: usize) -> usize {
    let too_far = max + 1;
    if a.len().abs_diff(b.len()) > max {
        return too_far;
    }
    let mut before = [too_far; 7];
    let mut prev = [too_far; 7];
    let mut row = [too_far; 7];
    for j in 0..=b.len().min(max) {
        prev[j + 3] = j;
    }
    for i in 1..=a.len() {
        row.fill(too_far);
        let mut close = false;
        for j in i.saturating_sub(max)..=b.len().min(i + max) {
            let k = j + 3 - i;
            row[k] = if j == 0 {
                i
            } else {
                let change = prev[k] + usize::from(a[i - 1] != b[j - 1]);
                let d = change.min(prev[k + 1] + 1).min(row[k - 1] + 1);
                if i >= 2 && j >= 2 && a[i - 2] == b[j - 1] && a[i - 1] == b[j - 2] { d.min(before[k] + 1) } else { d }
            };
            close |= row[k] <= max;
        }
        if !close {
            return too_far;
        }
        before = prev;
        prev = row;
    }
    prev[b.len() + 3 - a.len()].min(too_far)
}
pub(crate) fn closest(key: &str, known: impl IntoIterator<Item = impl AsRef<str>>) -> Option<String> {
    let max = if key.utf16_len() >= 8 { 2 } else { 1 };
    let lower = key.to_lowercase().encode_utf16().collect::<Vec<_>>();
    let mut closest = max + 1;
    let mut suggestion = None;
    let mut text = Vec::new();
    for candidate in known {
        let word = candidate.as_ref();
        text.clear();
        if word.is_ascii() {
            if lower.len().abs_diff(word.len()) > max {
                continue;
            }
            text.extend(word.bytes().map(|b| u16::from(b.to_ascii_lowercase())));
        } else {
            text.extend(word.to_lowercase().encode_utf16());
        }
        let cost = distance(&lower, &text, max);
        if cost < closest {
            closest = cost;
            suggestion = Some(word.to_owned());
            if cost == 0 {
                break;
            }
        }
    }
    suggestion
}
