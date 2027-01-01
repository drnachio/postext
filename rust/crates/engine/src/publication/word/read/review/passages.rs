//! Passages that an editor took away, joined or moved. A paragraph deleted
//! with its bookmark takes its lines out of the source. One whose text still
//! stands in the file lost only its bookmark, and stays.
use super::super::WordDocument;
use super::{
    ChangeKind, Edit, Issue, Plans, Record, Value, WordVariant,
    source::{self, blank, line_after, line_before, line_end, line_start},
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

/// A fragment of the map and what the file holds for it.
#[derive(Clone, Copy)]
pub(super) struct Passage<'a> {
    pub f: &'a Value,
    pub record: Option<&'a Record>,
}
impl<'a> Passage<'a> {
    pub fn id(&self) -> &'a str {
        self.f["id"].as_str().unwrap_or_default()
    }
    pub fn text(&self) -> &'a str {
        self.f["text"].as_str().unwrap_or_default()
    }
    pub fn role(&self) -> &'a str {
        self.f["role"].as_str().unwrap_or_default()
    }
    pub fn kind(&self) -> &'a str {
        self.f["target"]["kind"].as_str().unwrap_or_default()
    }
    pub fn chapter(&self) -> Option<usize> {
        (self.kind() == "markdown").then(|| self.f["target"]["chapter"].as_u64()).flatten().map(|n| n as usize)
    }
    pub fn range(&self) -> Range<usize> {
        let at = |i: usize| self.f["range"][i].as_u64().unwrap_or_default() as usize;
        at(0)..at(1).max(at(0))
    }
    /// It held something and holds nothing now.
    fn emptied(&self) -> bool {
        !self.text().trim().is_empty() && self.record.is_none_or(|r| r.empty() && !r.text.contains('\u{fffc}'))
    }
}

/// The parts of one text of the source, in one paragraph or in the boxes of
/// several pages.
pub(super) struct Unit<'a> {
    pub parts: Vec<Passage<'a>>,
    pub range: Range<usize>,
}
impl<'a> Unit<'a> {
    pub fn role(&self) -> &'a str {
        self.parts[0].role()
    }
    /// Whether the file holds text for it.
    pub fn alive(&self) -> bool {
        self.parts.iter().any(|p| p.record.is_some() && !p.emptied())
    }
    fn gone(&self) -> bool {
        self.parts.iter().all(|p| p.record.is_none())
    }
    fn tracked(&self) -> bool {
        self.parts.iter().filter_map(|p| p.record).any(|r| !r.tracked.is_empty())
    }
    pub fn first(&self) -> Option<&'a Record> {
        self.parts.iter().find_map(|p| p.record)
    }
    pub fn last(&self) -> Option<&'a Record> {
        self.parts.iter().rev().find_map(|p| p.record)
    }
    fn note(&self) -> bool {
        self.role() == "footnote"
    }
    /// A paragraph of its own in the source.
    pub fn block(&self) -> bool {
        let role = self.role();
        // The name and its speech have separate source bookmarks inside
        // one Word paragraph. The speaker is a label, like a figure prefix.
        !(role.starts_with("attr:")
            || role.starts_with("caption")
            || matches!(role, "cell" | "figure:label" | "comic:speaker" | "callout" | "note" | "opener"))
    }
    /// A paragraph that can be joined with the one beside it.
    fn prose(&self) -> bool {
        let role = self.role();
        role.is_empty()
            || matches!(role, "body" | "verse" | "quote")
            || ["para:", "list", "heading"].iter().any(|r| role.starts_with(r))
    }
    fn text(&self) -> String {
        self.parts.iter().map(Passage::text).collect()
    }
}

/// Lines of the source that go.
#[derive(Clone, Debug)]
struct Gone {
    at: Range<usize>,
    tracked: bool,
    stanza: bool,
}
/// What the paragraphs of a chapter say.
#[derive(Default)]
pub(super) struct Outline<'a> {
    pub original: Vec<u16>,
    pub units: Vec<Unit<'a>>,
    gone: Vec<Gone>,
    /// Notes without text, with their labels. They go when no mark calls
    /// them any more.
    notes: Vec<(String, Gone)>,
    edits: Vec<Edit>,
    /// Fragments whose lines go, which have no edit of their own.
    pub skip: BTreeSet<&'a str>,
}

/// The passages without bookmark whose paragraph still stands in the file
/// word for word, up to four of them in one. Takes those paragraphs from
/// the ones typed in the file.
pub(super) fn standing<'a>(
    doc: &WordDocument,
    passages: &[Passage<'a>],
    used: &mut BTreeSet<usize>,
) -> BTreeSet<&'a str> {
    let tight = |s: &str| s.split_whitespace().collect::<String>();
    let mut out: BTreeSet<&str> =
        passages.iter().map(Passage::id).filter(|id| doc.review.apart.contains(*id)).collect();
    let mut loose: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, l) in doc.review.loose.iter().enumerate().rev() {
        loose.entry(tight(&l.record.text)).or_default().push(i);
    }
    let mut at = 0;
    while at < passages.len() && !loose.is_empty() {
        let mut text = String::new();
        let run = passages[at..].iter().take(4).take_while(|p| p.record.is_none());
        let found = run.enumerate().find_map(|(n, p)| {
            text.push_str(&tight(p.text()));
            (!text.is_empty()).then(|| loose.get_mut(&text)?.pop()).flatten().map(|i| (n + 1, i))
        });
        if let Some((n, i)) = found {
            used.insert(i);
            out.extend(passages[at..at + n].iter().map(Passage::id));
        }
        at += found.map_or(1, |f| f.0);
    }
    // A previous import can have added this paragraph to the book.
    // Count each unmatched passage once, after surviving bookmarks
    // have had the first claim on their own paragraphs.
    for text in &doc.review.unplaced {
        if let Some(i) = loose.get_mut(&tight(text)).and_then(Vec::pop) {
            used.insert(i);
        }
    }
    out
}

fn hides(tail: &str) -> bool {
    let braces = tail.trim_start().strip_prefix('{').unwrap_or_default();
    braces.split([' ', '\t', '}']).any(|w| w == "hidden" || w == ".hidden" || w.starts_with("hidden="))
}
/// The fewest of `at` that, taken out, leave the others in order.
fn displaced(at: &[usize]) -> Vec<usize> {
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![None; at.len()];
    for (i, v) in at.iter().enumerate() {
        let n = ends.partition_point(|&j| at[j] <= *v);
        before[i] = n.checked_sub(1).map(|k| ends[k]);
        if n == ends.len() {
            ends.push(i);
        } else {
            ends[n] = i;
        }
    }
    let kept: BTreeSet<_> = std::iter::successors(ends.last().copied(), |&i| before[i]).collect();
    (0..at.len()).filter(|i| !kept.contains(i)).collect()
}

impl<'a> Outline<'a> {
    /// `list` holds the passages of the chapter in reading order. Nothing is
    /// read of a chapter where every one of them stands as it did.
    pub fn new(
        text: &str,
        list: &[Passage<'a>],
        kept: &BTreeSet<&str>,
        variant: WordVariant,
        typed: bool,
        cleared: &BTreeSet<String>,
    ) -> Self {
        let mut out = Self::default();
        let fixed = variant == WordVariant::Facsimile;
        let mut blocks: HashMap<(&str, &str), usize> = HashMap::new();
        for p in list {
            let block = p.f["block"].as_str().filter(|b| fixed && !b.is_empty());
            if let Some(&i) = block.and_then(|b| blocks.get(&(b, p.role()))) {
                let unit: &mut Unit<'_> = &mut out.units[i];
                let range = p.range();
                unit.range = unit.range.start.min(range.start)..unit.range.end.max(range.end);
                unit.parts.push(*p);
                continue;
            }
            blocks.extend(block.map(|b| ((b, p.role()), out.units.len())));
            out.units.push(Unit { parts: vec![*p], range: p.range() });
        }
        let places: Vec<_> = out
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.alive() && u.block() && !u.note())
            .filter_map(|(i, u)| Some((i, &u.first()?.place, &u.last()?.place)))
            .collect();
        let moved = displaced(&places.iter().map(|p| p.1.from).collect::<Vec<_>>());
        let moved: Vec<_> = moved.into_iter().map(|k| places[k].0).collect();
        let joins: Vec<_> = places
            .windows(2)
            .filter(|w| w[0].2.paragraphs.1 == w[1].1.paragraphs.0)
            .map(|w| (w[0].0, w[1].0))
            .collect();
        if !typed && moved.is_empty() && joins.is_empty() && !list.iter().any(Passage::emptied) {
            return out;
        }
        out.original = text.encode_utf16().collect();
        // A map that points elsewhere is refused where its fragments are read.
        if out.units.iter().any(|u| u.range.end > out.original.len()) {
            return out;
        }
        out.deletions(kept, cleared);
        out.rows(kept);
        for (a, b) in joins {
            if !(fixed && out.units[a].parts[0].f["block"] == out.units[b].parts[0].f["block"]) {
                out.join(a, b);
            }
        }
        for i in moved {
            let unit = &out.units[i];
            out.edits.push(Edit {
                at: unit.range.start..unit.range.start,
                text: String::new(),
                kind: ChangeKind::Paragraph,
                citation: None,
                issue: Some(Issue::Rejected("moved", unit.text())),
            });
        }
        out
    }
    /// The fragments whose loss the edits tell.
    pub fn told(&self) -> impl Iterator<Item = &'a str> {
        let gone = |u: &&Unit<'a>| {
            let at = &u.range;
            let lines = self.gone.iter().chain(self.notes.iter().map(|n| &n.1)).map(|g| &g.at);
            lines.chain(self.edits.iter().map(|e| &e.at)).any(|r| r.start <= at.start && at.end <= r.end)
        };
        // A stanza can be gone while a fence in its mapped range stays.
        self.skip.iter().copied().chain(self.units.iter().filter(gone).flat_map(|u| u.parts.iter().map(Passage::id)))
    }
    /// Whether the file still holds something of these lines. The note that a
    /// citation prints is part of its paragraph.
    fn alive_in(&self, r: &Range<usize>) -> bool {
        let cited = |u: &Unit<'_>| {
            let start = line_start(&self.original, u.range.start);
            u.note() && source::label(&self.line(start..u.range.start)).is_none()
        };
        self.units.iter().any(|u| u.range.start < r.end && r.start < u.range.end && u.alive() && !cited(u))
    }
    fn kept(unit: &Unit<'_>, kept: &BTreeSet<&str>) -> bool {
        unit.parts.iter().any(|p| kept.contains(p.id()))
    }
    fn line(&self, r: Range<usize>) -> String {
        source::text(&self.original[r])
    }
    fn deletions(&mut self, kept: &BTreeSet<&str>, cleared: &BTreeSet<String>) {
        for i in 0..self.units.len() {
            let unit = &self.units[i];
            if !unit.block() || unit.alive() || !unit.parts.iter().any(Passage::emptied) || Self::kept(unit, kept) {
                continue;
            }
            let start = line_start(&self.original, unit.range.start);
            let head = self.line(start..unit.range.start);
            let mut at = start..line_end(&self.original, unit.range.end.max(start));
            if unit.range.end > start && self.original[unit.range.end - 1] == 10 {
                at.end = unit.range.end - 1;
            }
            let tracked = unit.tracked();
            if unit.note() {
                if let Some(label) = source::label(&head).filter(|_| unit.gone() && !self.alive_in(&at)) {
                    // The call survives when the user has left the
                    // numbered story explicitly empty. Preserve an
                    // empty definition instead of orphaning that call.
                    if unit.parts.iter().all(|p| cleared.contains(p.id())) && unit.range.end == at.end {
                        let body = at.start + label.encode_utf16().count() + 1;
                        self.edits.push(Edit {
                            at: body..at.end,
                            text: String::new(),
                            kind: ChangeKind::Paragraph,
                            citation: None,
                            issue: None,
                        });
                    } else {
                        self.notes.push((label.to_owned(), Gone { at, tracked, stanza: false }));
                    }
                }
                continue;
            }
            let role = unit.role();
            if !(source::markers(&head) || role.starts_with("comic:") && head.ends_with(": "))
                || role.starts_with("heading") && hides(&self.line(unit.range.end..at.end))
            {
                continue;
            }
            if role == "verse" {
                // The first and last stanzas can own the opening and closing
                // lines in the map. Only runs() may take out a whole poem.
                let first = line_end(&self.original, at.start);
                if first < at.end && source::opens(&self.line(at.start..first)) {
                    at.start = first + 1;
                }
                let last = line_start(&self.original, at.end);
                if last > at.start && source::closes(&self.line(last..at.end)) {
                    at.end = last - 1;
                }
            }
            if role == "code" || role.starts_with("code:") {
                let (open, close) = (line_before(&self.original, at.start), line_after(&self.original, at.end));
                let (Some(open), Some(close)) = (open, close) else { continue };
                let (first, last) = (self.line(open.clone()), self.line(close.clone()));
                if source::fence(&first).is_none() || source::fence(&first) != source::fence(&last) {
                    continue;
                }
                at = open.start..close.end;
            }
            if self.alive_in(&at) {
                continue;
            }
            self.skip.extend(self.units[i].parts.iter().map(Passage::id));
            self.gone.push(Gone { at, tracked, stanza: role == "verse" });
        }
    }
    /// The rows of a table written in the text. The first stays while
    /// another does.
    fn rows(&mut self, kept: &BTreeSet<&str>) {
        let mut rows: BTreeMap<usize, (bool, bool)> = BTreeMap::new();
        for u in self.units.iter().filter(|u| u.role() == "cell") {
            let row = rows.entry(line_start(&self.original, u.range.start)).or_insert((true, false));
            row.0 &= u.gone() && !Self::kept(u, kept);
            row.1 |= !u.text().trim().is_empty();
        }
        let mut tables: Vec<Vec<(usize, bool)>> = vec![];
        for (at, (gone, said)) in rows {
            let gone = gone && said;
            let bar = |r: &Range<usize>| self.line(r.clone()).trim_start().starts_with('|');
            let above = line_before(&self.original, at).filter(bar).map(|r| r.start);
            let above = above.map(|a| (a, line_before(&self.original, a).map(|r| r.start)));
            match tables.last_mut() {
                Some(t) if t.last().is_some_and(|l| above.is_some_and(|(a, b)| a == l.0 || b == Some(l.0))) => {
                    t.push((at, gone));
                }
                _ => tables.push(vec![(at, gone)]),
            }
        }
        for t in tables {
            let whole = t.iter().all(|r| r.1);
            if whole {
                let last = t[t.len() - 1].0;
                self.gone.push(Gone { at: t[0].0..line_end(&self.original, last), tracked: false, stanza: false });
                continue;
            }
            for (at, _) in t[1..].iter().filter(|r| r.1) {
                self.gone.push(Gone { at: *at..line_end(&self.original, *at), tracked: false, stanza: false });
            }
        }
    }
    /// Joins two paragraphs that stand in one, with what went between them.
    fn join(&mut self, a: usize, b: usize) {
        let (left, right) = (&self.units[a], &self.units[b]);
        let (from, to) = (left.range.end, right.range.start);
        let reject = |out: &Self| Edit {
            at: from..from,
            text: String::new(),
            kind: ChangeKind::Paragraph,
            citation: None,
            issue: Some(Issue::Rejected("joined", out.units[b].text())),
        };
        let inside = |g: &Gone| from <= g.at.start && g.at.end <= to;
        let mut bare = left.prose() && right.prose() && from <= to;
        if bare {
            let mut at = from;
            let mut gone: Vec<_> = self.gone.iter().filter(|g| inside(g)).map(|g| g.at.clone()).collect();
            gone.sort_by_key(|r| r.start);
            for r in gone.into_iter().chain(std::iter::once(to..to)) {
                bare &= at > r.start || source::markers(&self.line(at..r.start).replace('\n', " "));
                at = at.max(r.end);
            }
        }
        if !bare {
            self.edits.push(reject(self));
            return;
        }
        let end = line_end(&self.original, to);
        let to = to + source::marker(&self.line(to..end));
        let tail = right.range.end..line_end(&self.original, right.range.end);
        let attributes = right.role().starts_with("heading") && !blank(&self.original[tail.clone()]);
        self.gone.retain(|g| !inside(g));
        for at in [Some(from..to), attributes.then_some(tail)].into_iter().flatten() {
            self.edits.push(Edit { at, text: String::new(), kind: ChangeKind::Paragraph, citation: None, issue: None });
        }
    }

    /// Adds the edits of the paragraphs to the ones within them.
    pub fn finish(mut self, plans: &mut Plans, review: &super::super::Review) {
        if !review.placements.is_empty() {
            for p in self.units.iter().flat_map(|u| &u.parts) {
                if let Some(&placed) = review.placements.get(p.id()) {
                    plans.placements.push((p.range(), placed));
                }
            }
            plans.placements.sort_by_key(|(r, _)| r.start);
        }
        let covered = |at: usize, gone: &[Gone]| {
            gone.iter().any(|g| g.at.contains(&at))
                || plans.edits.iter().any(|e| e.issue.is_none() && e.at.contains(&at))
        };
        for (label, note) in std::mem::take(&mut self.notes) {
            let label: Vec<u16> = label.encode_utf16().collect();
            let mut calls = self.original.windows(label.len()).enumerate().filter(|(_, w)| **w == label[..]);
            if calls.all(|(i, _)| note.at.contains(&i) || covered(i, &self.gone)) {
                self.gone.push(note);
            }
        }
        let runs = self.runs();
        for g in runs {
            let edit = self.lines(g);
            plans.edits.push(edit);
        }
        plans.edits.append(&mut self.edits);
    }
    /// Lines that go together, each run once. A container goes with the
    /// last of what it held.
    fn runs(&mut self) -> Vec<Gone> {
        let mut gone = std::mem::take(&mut self.gone);
        loop {
            gone.sort_by_key(|g| (g.at.start, g.at.end));
            let mut out: Vec<Gone> = vec![];
            for g in gone {
                match out.last_mut() {
                    Some(l) if g.at.start <= l.at.end || blank(&self.original[l.at.end..g.at.start]) => {
                        l.at.end = l.at.end.max(g.at.end);
                        l.tracked |= g.tracked;
                        l.stanza &= g.stanza;
                    }
                    _ => out.push(g),
                }
            }
            let mut grown = false;
            for g in &mut out {
                let around = line_before(&self.original, g.at.start).zip(line_after(&self.original, g.at.end));
                if let Some((open, close)) = around
                    && source::opens(&self.line(open.clone()))
                    && source::closes(&self.line(close.clone()))
                    && !self.alive_in(&open)
                {
                    g.at = open.start..close.end;
                    g.stanza = false;
                    grown = true;
                }
            }
            gone = out;
            if !grown {
                return gone;
            }
        }
    }
    /// Takes lines out with the blank line after them when another stands
    /// before. The last item of a list leaves the one that closes the list.
    fn lines(&self, g: Gone) -> Edit {
        let s = &self.original;
        let Range { mut start, mut end } = g.at;
        let mut text = "";
        if blank(&s[end..]) {
            if let Some(before) = line_before(s, start) {
                start = before.end;
                text = if s.last() == Some(&10) { "\n" } else { "" };
            }
            end = s.len();
        } else if g.stanza
            && let Some(after) = line_after(s, end)
            && source::closes(&self.line(after.clone()))
            && let Some(before) = line_before(s, start)
        {
            // Leave no empty stanza against the closing fence.
            start = before.end + 1;
            end = after.start;
        } else {
            end = (end + 1).min(s.len());
            let parted = start == 0 || {
                let previous = line_start(s, start - 1)..start;
                blank(&s[previous.clone()]) || g.stanza && source::opens(&self.line(previous))
            };
            while parted && end < s.len() && blank(&s[end..line_end(s, end)]) {
                end = (line_end(s, end) + 1).min(s.len());
            }
        }
        let kind = if g.tracked { ChangeKind::Tracked } else { ChangeKind::Paragraph };
        Edit { at: start..end, text: text.into(), kind, citation: None, issue: None }
    }
}

#[cfg(test)]
mod tests {
    use super::displaced;
    #[test]
    fn the_fewest_that_moved_are_found() {
        assert!(displaced(&[1, 2, 5, 9]).is_empty() && displaced(&[]).is_empty());
        assert_eq!(displaced(&[4, 1, 2, 3]), [0]);
        assert_eq!(displaced(&[1, 9, 2, 3]), [1]);
        assert_eq!(displaced(&[2, 3, 1]), [2]);
    }
}
