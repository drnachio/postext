//! Word facsimiles can place run-in text at the first caret and a proof
//! mark at the last. Those are display anchors, never source characters.
use super::{Result, Value, diff, field::Fields};
use std::ops::Range;

pub(super) const GENERATED: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct Edges {
    lead: usize,
    tail: usize,
}

fn gap(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 13 | 32 | 0xa0 | 0x2028 | 0x202f)
}

fn ink(text: &[u16]) -> bool {
    text.iter().any(|&u| !gap(u) && !matches!(u, 45 | 0xad | 0x2010 | 0x640))
}

// Older files repeated the same caret across every unit of a label.
// A line can wrap and acquire a generated hyphen in the middle.
fn leading(map: &[u32], text: &[u16], original: &[u16], limit: usize) -> usize {
    let Some(&first) = map.first() else { return 0 };
    if first == GENERATED {
        let n = map.iter().take_while(|&&v| v == GENERATED).count();
        return if ink(&text[..n]) { n } else { 0 };
    }
    let Some(rest) = map.get(1..) else { return 0 };
    if rest.first() != Some(&first) || limit == 0 {
        return 0;
    }
    let n = map.iter().take(limit).take_while(|&&v| v == first || v == GENERATED).count();
    // An authored leading atom may itself print the same address many
    // times. Leave its complete span to the normal atom checks.
    if n == limit && limit < map.len() && map[n] == first {
        return n;
    }
    let last = map[..n].iter().rposition(|&v| v == first).unwrap_or_default();
    if last > 0
        && gap(text[last - 1])
        && original.get(first as usize) == Some(&text[last])
        && diff::boundary(original, first as usize)
        && diff::boundary(text, last)
    {
        return last;
    }
    n
}

fn trailing(map: &[u32], text: &[u16], original: &[u16]) -> usize {
    let Some(&last) = map.last() else { return 0 };
    if last == GENERATED {
        let n = map.iter().rev().take_while(|&&v| v == GENERATED).count();
        return if ink(&text[text.len() - n..]) { n } else { 0 };
    }
    if map.len() < 3 || map[map.len() - 2] != last {
        return 0;
    }
    let n = map.iter().rev().take_while(|&&v| v == last).count();
    let start = text.len() - n;
    // The spacer was a literal space or a tab after justification.
    // The source can end in a surrogate pair. Its low half remains
    // part of the authored scalar even if the old tab points there.
    // A one-letter paragraph can share this address with the entire
    // run-in. A later space inside the prefix cannot prove a suffix.
    for i in start + 1..text.len() - 1 {
        if (i == start + 1 || text[i] == 9)
            && gap(text[i])
            && original.get(last as usize) == Some(&text[i - 1])
            && diff::boundary(original, last as usize + 1)
            && diff::boundary(text, i)
        {
            return text.len() - i;
        }
    }
    0
}

impl Edges {
    pub fn recover(
        fields: &mut Fields,
        raw: &Value,
        original: &[u16],
        range: &Range<usize>,
        text: &[u16],
        map: &[u32],
    ) -> Result<Self> {
        if !matches!(raw["role"].as_str(), Some("body" | "list" | "quote")) || raw["target"]["kind"] != "markdown" {
            return Ok(Self::default());
        }
        let tail = trailing(map, text, original);
        let stop = map.len() - tail;
        let limit = raw["atoms"][0]["at"].as_u64().and_then(|v| usize::try_from(v).ok()).unwrap_or(stop);
        let mut lead = leading(&map[..stop], &text[..stop], original, limit.min(stop));
        if (lead == 0 && tail == 0) || !fields.inside_callout(original, range)? {
            return Ok(Self::default());
        }
        // A detached label can end with the very same glyph as the
        // next list marker or fence. No paragraph starts on that marker.
        if lead > 0 && lead + 1 == stop && map[0] == map[lead] && !fields.run_in_start(map[lead] as usize) {
            lead = stop;
        }
        Ok(Self { lead, tail })
    }

    pub fn clear(&self, map: &mut [u32]) {
        let stop = map.len() - self.tail;
        map[..self.lead].fill(GENERATED);
        map[stop..].fill(GENERATED);
    }

    /// The one historical pseudo-atom whose range can start on a low
    /// surrogate (#2650). Discard it only when it exactly describes the
    /// repeated final unit preceding the generated tab.
    pub fn spacer(&self, a: &Value, at: usize, text: &[u16], map: &[u32]) -> bool {
        if self.tail < 2 || at == 0 || at != text.len() - self.tail || text[at] != 9 || a["kind"] != "tab" {
            return false;
        }
        let previous = map[at - 1];
        previous != GENERATED
            && map[at] == previous
            && a["start"].as_u64() == Some(u64::from(previous))
            && a["end"].as_u64() == Some(u64::from(previous) + 1)
    }

    pub fn extend(&mut self, len: usize, next: Self, other: usize) {
        if self.lead == len {
            self.lead += next.lead;
        }
        self.tail = if next.tail == other { self.tail + other } else { next.tail };
    }

    pub fn protects(&self, span: &Range<usize>, len: usize) -> bool {
        span.start < self.lead || span.end > len - self.tail || (self.lead + self.tail >= len && len != 0)
    }
}
