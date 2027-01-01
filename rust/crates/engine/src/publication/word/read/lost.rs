//! Fragments whose bookmark went with a text replaced whole. Google Docs
//! removes a bookmark when all it holds is replaced, and Word can do so to
//! a paragraph typed over. The paragraph stays in its place with the new
//! text. So text outside every bookmark, where a fragment without bookmark
//! stood, is that fragment.
//!
//! The neighbours tell the place. Fragments are written in reading order,
//! so the ones without bookmark between two that kept theirs stood between
//! those two. They pair in order with the loose paragraphs there when there
//! are as many of one as of the other and each can be its fragment. With
//! more of one than of the other, each pairs with the paragraph most like
//! it: set as it was, and sharing its words. A cell has a place of its own
//! in its table, and a note is the one its mark calls.
use super::{Index, Loose, Record, Review, Value, align, look};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Paragraphs that the writer sets outside every fragment, as they are
/// compared, with how many times each stands in the file.
pub(super) type Furniture = BTreeMap<String, usize>;

/// Its words, whatever objects stand among them. A page number can be a
/// field in one file and nothing in another.
pub(super) fn key(text: &str) -> String {
    align::loose(&text.replace('\u{fffc}', " "))
}
fn text(f: &Value) -> &str {
    f["text"].as_str().unwrap_or_default()
}
fn id(f: &Value) -> &str {
    f["id"].as_str().unwrap_or_default()
}
fn role(f: &Value) -> &str {
    f["role"].as_str().unwrap_or_default()
}
/// The resource whose cell the fragment is.
fn cell(f: &Value) -> Option<&str> {
    let target = &f["target"];
    (target["kind"] == "resource" && target["field"] == "cell").then(|| target["resourceId"].as_str()).flatten()
}

/// How the writer set the text that a map written again names.
pub(super) struct Written<'a> {
    pub furniture: &'a Furniture,
    pub records: &'a BTreeMap<String, Record>,
}
#[derive(Default)]
pub(super) struct Restored {
    /// Paragraphs of the body among the ones placed.
    pub top: usize,
    /// Fragments told from the text beside them by likeness alone.
    pub placements: Index<bool>,
}

impl Record {
    /// The kind of text at `at`: bold, italic or code.
    fn kind(&self, at: usize) -> Option<u8> {
        let n = self.looks.partition_point(|l| l.1 <= at);
        self.looks.get(n).map(|l| l.2 & (look::BOLD | look::ITALIC | look::CODE))
    }
    fn first(&self) -> usize {
        self.text.encode_utf16().take_while(|&u| matches!(u, 9 | 10 | 13 | 32 | 0xa0 | 0x2028 | 0x2029)).count()
    }
}

const HEAD: usize = 24;
fn head(text: &str) -> String {
    align::loose(text).chars().take(HEAD).collect()
}
/// Whether a paragraph begins as the fragment that follows it did.
fn half(loose: &str, written: &str) -> bool {
    let typed = head(loose);
    typed.chars().count() >= 4 && align::loose(written).starts_with(&typed)
}

/// A paragraph split in an editor that moved its bookmark to the second
/// half. The first half is the fragment's own text.
fn rejoin(fragments: &[Value], review: &mut Records<'_>) -> usize {
    let mut at: Vec<_> = review.records.iter().map(|(id, r)| (r.place.from, id.clone())).collect();
    at.sort_unstable();
    let known: HashMap<_, _> = fragments.iter().map(|f| (id(f), text(f))).collect();
    let mut top = 0;
    for i in (0..review.loose.len()).rev() {
        let l = &review.loose[i];
        let Some((from, name)) = at.get(at.partition_point(|r| r.0 < l.record.place.to)) else {
            continue;
        };
        if l.after.is_some()
            || l.before.is_some()
            || review.loose.get(i + 1).is_some_and(|n| n.record.place.from < *from)
            || review.records[name].place.container != l.record.place.container
        {
            continue;
        }
        let Some(written) = known.get(name.as_str()) else {
            continue;
        };
        if !half(&l.record.text, written) || align::loose(written).starts_with(&head(&review.records[name].text)) {
            continue;
        }
        let l = review.loose.remove(i);
        top += usize::from(l.top);
        if let Some(r) = review.records.get_mut(name) {
            r.prepend(l.record, true);
        }
    }
    top
}

/// Which fragment each note of the file is, told by the marks that call it.
/// The writer sets one note for each mark, in the order of the marks.
fn owners(fragments: &[Value], records: &Index<Record>) -> HashMap<String, String> {
    let notes: Vec<_> = fragments.iter().filter(|f| role(f) == "footnote").map(id).collect();
    let calls: Vec<_> = fragments
        .iter()
        .map(|f| {
            let atoms = f["atoms"].as_array().map(Vec::as_slice).unwrap_or_default();
            (id(f), atoms.iter().filter(|a| a["kind"] == "footnote" || a["kind"] == "citation-note").count())
        })
        .filter(|c| c.1 > 0)
        .collect();
    let mut out = HashMap::new();
    if calls.iter().map(|c| c.1).sum::<usize>() != notes.len() {
        return out;
    }
    let mut at = 0;
    for (id, n) in calls {
        if let Some(r) = records.get(id).filter(|r| r.notes.len() == n) {
            out.extend(r.notes.iter().map(|n| n.1.clone()).zip(notes[at..at + n].iter().map(|s| s.to_string())));
        }
        at += n;
    }
    out
}

/// The parts of a review that change when a text finds its fragment.
pub(super) struct Records<'a> {
    pub records: &'a mut Index<Record>,
    pub loose: &'a mut Vec<Loose>,
    pub blanks: &'a [(usize, usize)],
}
/// Join the lines of a fragment in document order.
fn joined(lines: &[Loose]) -> Record {
    let mut records = lines.iter().rev().map(|l| l.record.clone());
    let last = records.next().expect("the line that was paired");
    records.fold(last, |mut all, line| {
        all.prepend(line, true);
        all
    })
}

impl Review {
    pub(super) fn cleared_notes(&self) -> BTreeSet<String> {
        if self.empty_notes.is_empty() {
            return BTreeSet::new();
        }
        let Some(fragments) = self.source.as_ref().and_then(|map| map["fragments"].as_array()) else {
            return BTreeSet::new();
        };
        owners(fragments, &self.records)
            .into_iter()
            .filter_map(|(key, id)| self.empty_notes.contains(&key).then_some(id))
            .collect()
    }
    /// A chapter can consist of a single stanza. When its opening
    /// paragraph goes, so does the only source bookmark. Require the
    /// chapter mark, the verse style and the complete unedited suffix.
    fn remaining_verse(&self, f: &Value) -> bool {
        self.chapters == 1
            && self.records.is_empty()
            && role(f) == "verse"
            && f["target"]["kind"] == "markdown"
            && self.loose.iter().all(|l| l.top && l.record.place.style == "PostextVerse")
            && text(f).split('\u{2029}').skip(1).map(str::trim).eq(self.loose.iter().map(|l| l.record.text.trim()))
    }

    pub(super) fn repair(&mut self, fragments: &[Value], written: Option<&Written<'_>>) {
        if self.damaged || self.loose.is_empty() {
            return;
        }
        if let [f] = fragments
            && self.remaining_verse(f)
        {
            self.records.insert(id(f).to_owned(), joined(&self.loose));
            self.unmapped = self.unmapped.saturating_sub(self.loose.len());
            self.loose.clear();
            return;
        }
        let mut parts = Records { records: &mut self.records, loose: &mut self.loose, blanks: &self.blanks };
        let mut top = rejoin(fragments, &mut parts);
        let restored = restore(fragments, &mut parts, written);
        top += restored.top;
        parts.attach(fragments);
        self.alike = restored.placements.values().filter(|v| **v).count();
        self.placements = restored.placements;
        self.unmapped = self.unmapped.saturating_sub(top);
    }
}

/// Gives the fragments that lost their bookmark the text of their place.
fn restore(fragments: &[Value], review: &mut Records<'_>, written: Option<&Written<'_>>) -> Restored {
    let mut out = Restored::default();
    // A copy that an editor renamed stands for its fragment.
    let copies: BTreeMap<_, _> = review
        .records
        .keys()
        .filter_map(|k| {
            let (id, n) = k.rsplit_once("_Copy_")?;
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| (id.to_owned(), k.clone()))
        })
        .collect();
    let places: Vec<_> = fragments
        .iter()
        .map(|f| review.records.get(id(f)).or_else(|| review.records.get(copies.get(id(f))?)).map(|r| r.place.clone()))
        .collect();
    // A fragment without text and without bookmark says nothing.
    let order: Vec<_> =
        (0..fragments.len()).filter(|&i| places[i].is_some() || !text(&fragments[i]).trim().is_empty()).collect();
    if order.iter().all(|&i| places[i].is_some()) {
        return out;
    }
    let generated: BTreeSet<_> = fragments.iter().filter(|f| f["target"]["kind"] == "generated").map(id).collect();
    let boxes: BTreeSet<_> = review.records.values().map(|r| r.place.container).collect();
    let mut furniture = written.map(|w| w.furniture.clone()).unwrap_or_default();
    let candidates: Vec<usize> = (0..review.loose.len())
        .filter(|&k| {
            let l = &review.loose[k];
            if l.before.is_some() {
                return false;
            }
            if let Some(after) = &l.after {
                return generated.contains(after.as_str());
            }
            // Text in a box without any bookmark is decoration.
            if !boxes.contains(&l.record.place.container) && l.record.place.note.is_none() {
                return false;
            }
            match furniture.get_mut(&key(&l.record.text)) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            }
        })
        .collect();

    // What the fragments that kept their bookmark say about their kind.
    let mut styles: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    let mut tables: HashMap<&str, usize> = HashMap::new();
    for (f, place) in fragments.iter().zip(&places) {
        if let Some(place) = place {
            styles.entry(role(f)).or_default().insert(&place.style);
            if let (Some(resource), Some(table)) = (cell(f), place.table) {
                tables.insert(resource, table);
            }
        }
    }
    let cells: BTreeSet<_> = tables.values().copied().collect();
    let owners = owners(fragments, review.records);
    let owned: BTreeSet<_> = owners.values().map(String::as_str).collect();
    let notes = review.records.values().map(|r| &r.place).chain(review.loose.iter().map(|l| &l.record.place));
    let has_notes = notes.into_iter().any(|p| p.note.is_some());
    let loose = &*review.loose;
    // A line of a stanza that lost its bookmark is of no other fragment.
    let mut stanzas: HashMap<&str, BTreeSet<usize>> = HashMap::new();
    for &i in order.iter().filter(|&&i| places[i].is_none() && text(&fragments[i]).contains('\u{2029}')) {
        for line in text(&fragments[i]).split('\u{2029}').map(str::trim).filter(|l| !l.is_empty()) {
            stanzas.entry(line).or_default().insert(i);
        }
    }
    let fits = |i: usize, k: usize| {
        let (f, place) = (&fragments[i], &loose[k].record.place);
        if stanzas.get(loose[k].record.text.trim()).is_some_and(|own| !own.contains(&i)) {
            return false;
        }
        let note = role(f) == "footnote";
        if place.note.is_some() && !note || place.note.is_none() && note && has_notes {
            return false;
        }
        match place.note.as_ref().and_then(|n| owners.get(n)) {
            Some(owner) if owner != id(f) => return false,
            None if owned.contains(id(f)) => return false,
            _ => {}
        }
        match (cell(f), place.table) {
            (Some(resource), Some(table)) if tables.get(resource).is_none_or(|&t| t == table) => {}
            (Some(_), _) => return false,
            (None, Some(table)) if cells.contains(&table) => return false,
            _ => {}
        }
        styles.get(role(f)).is_none_or(|own| own.contains(place.style.as_str()))
    };
    let likeness = |i: usize, k: usize| {
        let f = &fragments[i];
        let was = written.and_then(|w| w.records.get(id(f))).and_then(|r| r.kind(r.first()));
        let now = &loose[k].record;
        let same = was.is_some() && was == now.kind(now.first());
        1. + if same { 2. } else { 0. } + align::shared(text(f), &now.text)
    };

    let mut put: Vec<(usize, usize)> = vec![];
    let mut at = 0;
    while at < order.len() {
        if places[order[at]].is_some() {
            at += 1;
            continue;
        }
        let end = order[at..].iter().position(|&i| places[i].is_some()).map_or(order.len(), |n| at + n);
        let mut run = &order[at..end];
        let before = at.checked_sub(1).map(|k| order[k]);
        let after = order.get(end).copied();
        at = end;
        let low = before.and_then(|i| places[i].as_ref()).map_or(0, |p| p.to);
        let high = after.and_then(|i| places[i].as_ref()).map_or(usize::MAX, |p| p.from);
        let mut there: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|&k| loose[k].record.place.from > low && loose[k].record.place.from < high)
            .collect();
        // What follows a generated number to the end of its paragraph is the
        // fragment written right after it.
        if let (Some(i), Some(&k)) = (before, there.first())
            && loose[k].after.as_deref() == Some(id(&fragments[i]))
            && fits(run[0], k)
        {
            put.push((run[0], k));
            run = &run[1..];
        }
        there.retain(|&k| loose[k].after.is_none());
        if let (Some(i), Some(&k)) = (after, there.last())
            && half(&loose[k].record.text, text(&fragments[i]))
        {
            there.pop();
        }
        if run.is_empty() || there.is_empty() {
            continue;
        }
        if run.len() == there.len() && run.iter().zip(&there).all(|(&i, &k)| fits(i, k)) {
            put.extend(run.iter().copied().zip(there));
            continue;
        }
        // As many cells as paragraphs of their table, the empty ones
        // counted: each is the paragraph in its place.
        let table = loose[there[0]].record.place.table;
        let resource = cell(&fragments[run[0]]);
        if let (Some(table), Some(_)) = (table, resource)
            && run.iter().all(|&i| cell(&fragments[i]) == resource)
            && there.iter().all(|&k| loose[k].record.place.table == Some(table) && fits(run[0], k))
        {
            let mut seats: Vec<_> = there.iter().map(|&k| (loose[k].record.place.from, Some(k))).collect();
            let blank = review.blanks.iter().filter(|b| b.0 > low && b.0 < high && b.1 == table);
            seats.extend(blank.map(|b| (b.0, None)));
            seats.sort_unstable();
            if seats.len() == run.len() {
                put.extend(run.iter().zip(seats).filter_map(|(&i, (_, k))| Some((i, k?))));
                continue;
            }
        }
        if run.len() * there.len() > 40_000 {
            continue;
        }
        let weight = |i: usize, j: usize| {
            (cell(&fragments[run[i]]).is_none() && fits(run[i], there[j])).then(|| likeness(run[i], there[j]))
        };
        let pairs = align::in_order(run.len(), there.len(), weight);
        for &i in run {
            out.placements.insert(id(&fragments[i]).to_owned(), false);
        }
        for &(i, _) in &pairs {
            out.placements.insert(id(&fragments[run[i]]).to_owned(), true);
        }
        put.extend(pairs.into_iter().map(|(i, j)| (run[i], there[j])));
    }
    drop((styles, tables));
    let mut gone: BTreeSet<_> = put.iter().map(|p| p.1).collect();
    for (i, k) in put {
        let own = super::beside::lines(review.loose, k, text(&fragments[i]), &gone);
        out.top += review.loose[own.clone()].iter().filter(|l| l.top).count();
        gone.extend(own.clone());
        let mut record = joined(&review.loose[own]);
        record.replaced = true;
        review.records.insert(id(&fragments[i]).to_owned(), record);
    }
    let mut k = 0;
    review.loose.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
    out
}

/// Leaves the paragraphs that the writer did not set. An editor can turn a
/// field or a style that marked one into plain text. One between two of
/// those is a line that the book no longer gives.
pub(super) fn drop_furniture(review: &mut Review, furniture: &Furniture) {
    let mut left = furniture.clone();
    let mut starts: Vec<_> = review.records.values().map(|r| r.place.from).collect();
    starts.sort_unstable();
    let mut runs: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
    for (i, l) in review.loose.iter().enumerate() {
        let own = left.get_mut(&key(&l.record.text)).filter(|n| **n > 0).map(|n| *n -= 1).is_some();
        runs.entry(starts.partition_point(|&s| s < l.record.place.from)).or_default().push((i, own));
    }
    let mut gone = BTreeSet::new();
    for run in runs.values() {
        if let (Some(a), Some(b)) = (run.iter().position(|v| v.1), run.iter().rposition(|v| v.1)) {
            gone.extend(run[a..=b].iter().map(|v| v.0));
        }
    }
    let mut i = 0;
    review.loose.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
}
