//! Text typed in the paragraph of a fragment, beside its bookmark, is text
//! of the fragment. An editor leaves the bookmark where it was.
use super::{Loose, Record, Value, lost::Records};
use std::{collections::BTreeSet, ops::Range};

fn moved(by: usize, record: Record, into: &mut Record) {
    into.held.extend(record.held.into_iter().map(|pos| pos + by));
    into.runs.extend(record.runs.into_iter().map(|(a, b, f)| (a + by, b + by, f)));
    into.looks.extend(record.looks.into_iter().map(|(a, b, l)| (a + by, b + by, l)));
    into.equations.extend(record.equations.into_iter().map(|(at, eq)| (at + by, eq)));
    into.tracked.extend(record.tracked.into_iter().map(|(a, b)| (a + by, b + by)));
    into.comments.extend(record.comments.into_iter().map(|(id, a, b)| (id, a + by, b + by)));
    into.notes.extend(record.notes.into_iter().map(|(at, note)| (at + by, note)));
    into.text.push_str(&record.text);
    into.units += record.units;
}

impl Record {
    /// Whether it says nothing.
    pub(super) fn empty(&self) -> bool {
        self.text.trim().is_empty() && self.equations.is_empty()
    }
    /// Puts text before this one, with a paragraph mark between the two when
    /// it is the first half of a paragraph.
    pub(super) fn prepend(&mut self, mut head: Record, parted: bool) {
        if parted {
            head.text.push('\u{2029}');
            head.units += 1;
        }
        let own = std::mem::take(self);
        head.complete = own.complete;
        // It stands where the fragment does.
        head.place = if parted {
            let paragraphs = (head.place.paragraphs.0, own.place.paragraphs.1);
            super::Place { to: own.place.to, paragraphs, ..head.place }
        } else {
            own.place.clone()
        };
        moved(head.units, own, &mut head);
        *self = head;
    }
    fn append(&mut self, tail: Record) {
        moved(self.units, tail, self);
    }
}

/// The loose paragraphs around the one at `at` that are lines of the same
/// `text`. A stanza is one passage, set in a paragraph for each line.
pub(super) fn lines(list: &[Loose], at: usize, text: &str, taken: &BTreeSet<usize>) -> Range<usize> {
    let lines: Vec<_> = text.split('\u{2029}').map(str::trim).collect();
    let mut out = at..at + 1;
    let Some(own) = lines.iter().position(|l| *l == list[at].record.text.trim()) else {
        return out;
    };
    let same = |k: usize| {
        let l = &list[k];
        let free = !taken.contains(&k) && l.after.is_none() && l.before.is_none();
        (free && l.record.place.container == list[at].record.place.container).then(|| l.record.text.trim())
    };
    let mut line = own;
    while out.end < list.len()
        && let Some(n) = same(out.end).and_then(|t| lines[line + 1..].iter().position(|l| *l == t))
    {
        line += n + 1;
        out.end += 1;
    }
    line = own;
    while out.start > 0
        && let Some(n) = same(out.start - 1).and_then(|t| lines[..line].iter().rposition(|l| *l == t))
    {
        line = n;
        out.start -= 1;
    }
    out
}

impl Records<'_> {
    /// Gives the text beside a bookmark to its fragment. Text between a
    /// label that the writer prints and the words of the book is the book's.
    pub(super) fn attach(&mut self, fragments: &[Value]) {
        let generated: BTreeSet<_> =
            fragments.iter().filter(|f| f["target"]["kind"] == "generated").filter_map(|f| f["id"].as_str()).collect();
        let list = std::mem::take(self.loose);
        for l in list {
            let own = |id: &Option<String>| id.clone().filter(|id| !generated.contains(id.as_str()));
            let Loose { record, after, before, .. } = l;
            if after.is_none() && before.is_none() {
                self.loose.push(Loose { record, after, before, ..l });
                continue;
            }
            if record.empty() && (own(&before).is_none() || own(&after).is_none()) {
                continue;
            }
            if let Some(r) = own(&after).and_then(|id| self.records.get_mut(&id)) {
                r.append(record);
            } else if let Some(r) = own(&before).and_then(|id| self.records.get_mut(&id)) {
                r.prepend(record, false);
            } else if let Some(r) = after.and_then(|id| self.records.get_mut(&id)) {
                r.append(record);
            } else if let Some(r) = before.and_then(|id| self.records.get_mut(&id)) {
                r.prepend(record, false);
            }
        }
    }
}
