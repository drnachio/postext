//! Paragraphs typed between two passages, or where a chapter starts or
//! ends. Its style and its list tell what each one is.
use super::super::{
    Flags, Loose, Record, WordDocument,
    inline::{escape, guard},
};
use super::{
    Change, ChangeKind, ChangeStatus, Edit, Issue, Offset, ResourceTarget,
    passages::{Outline, Passage, Unit},
    source::{self, Item, line_after, line_before, line_end, line_start},
};
use crate::ResourceField;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Heading(u8),
    Item { ordered: bool, level: usize },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    After,
    Before,
}

/// Notes typed in the file, by the name that a mark gives them. Each gets a
/// label that no chapter has.
#[derive(Default)]
pub(super) struct Notes {
    texts: BTreeMap<String, (String, String)>,
}
impl Notes {
    pub fn new(doc: &WordDocument, passages: &[Passage<'_>], texts: &[&str], editor: bool) -> Self {
        let review = &doc.review;
        let own = passages.iter().filter(|p| p.role() == "footnote");
        let (all, standing) = own.fold((0, 0), |(n, k), p| (n + 1, k + usize::from(p.record.is_some())));
        let marked: BTreeSet<_> = review.records.values().filter_map(|r| r.place.note.as_deref()).collect();
        let mut out: BTreeMap<String, (String, String)> = BTreeMap::new();
        for l in &review.loose {
            let Some(note) = l.record.place.note.as_deref().filter(|n| !marked.contains(n)) else { continue };
            // The writer numbers its notes from one. Google Docs numbers all
            // of them again, so a new one shows when none is missing.
            let number = note.trim_start_matches("end").parse::<usize>().unwrap_or_default();
            let text = markdown(&l.record, &Self::default());
            if text.is_empty() || standing < all && number <= all {
                continue;
            }
            let entry = out.entry(note.to_owned()).or_insert_with(|| {
                let key = if !editor {
                    note.to_owned()
                } else if let Some(id) = note.strip_prefix("end") {
                    format!("e{id}")
                } else {
                    format!("f{note}")
                };
                let label = (1..).map(|k| if k == 1 { format!("[^w{key}]") } else { format!("[^w{key}_{k}]") });
                let free = |label: &String| !texts.iter().any(|t| t.contains(label.as_str()));
                ({ label }.find(free).unwrap_or_default(), String::new())
            });
            if !entry.1.is_empty() {
                entry.1.push(' ');
            }
            entry.1.push_str(&text);
        }
        Self { texts: out }
    }
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
    /// The label and the text of the note that the mark at `at` calls.
    pub fn at(&self, r: &Record, at: usize) -> Option<&(String, String)> {
        self.texts.get(&r.notes.iter().find(|n| n.0 == at)?.1)
    }
    /// The texts of the notes that the new words of a chapter call.
    pub fn close(&self, original: &[u16], edits: &mut Vec<Edit>) {
        let called = |label: &str| edits.iter().any(|e| e.issue.is_none() && e.text.contains(label));
        let list: Vec<_> =
            self.texts.values().filter(|n| called(&n.0)).map(|(label, text)| format!("{label}: {text}")).collect();
        if list.is_empty() {
            return;
        }
        let end = original.len();
        let closed = original.last() == Some(&10);
        let text =
            format!("{}{}{}", if closed { "\n" } else { "\n\n" }, list.join("\n\n"), if closed { "\n" } else { "" });
        edits.push(Edit { at: end..end, text, kind: ChangeKind::Paragraph, citation: None, issue: None });
    }
}

/// The words of a paragraph with the marks set on them.
fn markdown(r: &Record, notes: &Notes) -> String {
    let units: Vec<u16> = r.text.encode_utf16().collect();
    let mut out = String::new();
    let mut at = 0;
    let mut plain = |from: usize, to: usize, flags: Option<&Flags>| {
        let mut text = String::new();
        let mut start = from;
        for i in from..to {
            if units[i] == 0xfffc {
                text.push_str(&escape(&source::text(&units[start..i])));
                if let Some((tex, _)) = r.equations.get(&i) {
                    text.push_str(&format!("${tex}$"));
                } else if let Some((label, _)) = notes.at(r, i) {
                    text.push_str(label);
                }
                start = i + 1;
            }
        }
        text.push_str(&escape(&source::text(&units[start..to])));
        let text = text.replace('\n', "\\\n");
        out.push_str(&flags.map_or(text.clone(), |f| super::marks::wrap(&text, f)));
    };
    for (from, to, flags) in &r.runs {
        plain(at, *from, None);
        plain(*from, *to, Some(flags));
        at = *to;
    }
    plain(at, units.len(), None);
    out.trim().to_owned()
}
impl WordDocument {
    fn kind(&self, l: &Loose) -> Kind {
        let mut outline = l.role.outline;
        let mut list = l.role.list.clone();
        let mut named = None;
        for s in self.chain(&l.record.place.style).take(12) {
            let name = s.name.to_lowercase();
            if let Some(level) = name.strip_prefix("heading ").and_then(|n| n.parse().ok())
                && (1..=6).contains(&level)
            {
                outline = outline.or(Some(level));
                break;
            }
            outline = outline.or(s.outline);
            list = list.or_else(|| s.list.clone());
            if name.starts_with("list bullet") || name.starts_with("list number") {
                named = named.or(Some(name.starts_with("list number")));
            }
        }
        if let Some(level) = outline {
            return Kind::Heading(level);
        }
        if let Some((id, level)) = list {
            let base = self.numbering.ids.get(&id).map(|n| n.0.clone()).unwrap_or_default();
            let ordered = self.numbering.levels.get(&(base, level)).is_some_and(|l| l.0);
            return Kind::Item { ordered, level };
        }
        named.map_or(Kind::Plain, |ordered| Kind::Item { ordered, level: 0 })
    }
    /// A line of a contents list or an index that an editor turned to text.
    fn listed(&self, style: &str) -> bool {
        ["toc", "index", "postexttoc", "postextindex"].iter().any(|k| style.to_lowercase().starts_with(k))
    }
}

/// The marker of a paragraph and the break that parts it from `line`, whose
/// item stands `depth` levels deep.
fn shape(kind: Kind, line: &str, above: &[u16], depth: usize, side: Side) -> (String, &'static str) {
    let Kind::Item { ordered, level } = kind else {
        return match kind {
            Kind::Heading(level) => (format!("{} ", "#".repeat(level.into())), "\n\n"),
            _ => (String::new(), "\n\n"),
        };
    };
    let mark = |indent: &str| format!("{indent}{} ", if ordered { "1." } else { "-" });
    let Some(mut item) = Item::of(line) else {
        return (mark(&"  ".repeat(level)), "\n\n");
    };
    if side == Side::After && level > depth {
        return (mark(&" ".repeat(item.len)), "\n");
    }
    // An item of the list that holds this one.
    let lines = source::text(above);
    for line in lines.lines().rev().take(400) {
        if level >= depth || side == Side::Before {
            break;
        }
        match Item::of(line) {
            Some(outer) if outer.indent.len() < item.indent.len() => {
                item = outer;
                if item.indent.is_empty() || item.indent.len() <= level * 2 {
                    break;
                }
            }
            _ => {}
        }
    }
    (item.mark(u64::from(side == Side::After)), "\n")
}

/// Whether the paragraph stands in the containers of the source that hold
/// the passage beside it.
fn within(l: &Loose, unit: &Unit<'_>) -> bool {
    let (Some(first), Some(last)) = (unit.first(), unit.last()) else {
        return false;
    };
    let (own, role) = (&l.record.place, unit.role());
    first.place.table == own.table
        && first.place.container == own.container
        && (last.place.style == own.style || !(role.starts_with("para:") || role == "verse"))
}
fn after(o: &Outline<'_>, unit: &Unit<'_>, inside: bool) -> usize {
    let s = &o.original;
    let mut at = unit.range.end;
    at = if at > 0 && s[at - 1] == 10 { at - 1 } else { line_end(s, at) };
    let line = |r: &std::ops::Range<usize>| source::text(&s[r.clone()]);
    if unit.role() == "code" || unit.role().starts_with("code:") {
        at = line_after(s, at).filter(|r| source::fence(&line(r)).is_some()).map_or(at, |r| r.end);
    }
    while !inside && let Some(next) = line_after(s, at).filter(|r| source::closes(&line(r))) {
        at = next.end;
    }
    at
}
fn before(o: &Outline<'_>, unit: &Unit<'_>, inside: bool) -> usize {
    let s = &o.original;
    let mut at = line_start(s, unit.range.start);
    let line = |r: &std::ops::Range<usize>| source::text(&s[r.clone()]);
    if unit.role() == "code" || unit.role().starts_with("code:") {
        at = line_before(s, at).filter(|r| source::fence(&line(r)).is_some()).map_or(at, |r| r.start);
    }
    while !inside && let Some(prev) = line_before(s, at).filter(|r| source::opens(&line(r))) {
        at = prev.start;
    }
    at
}

/// Puts the paragraphs that no passage holds beside the nearest one. Gives
/// the edits of each chapter, and says how many found no place.
pub(super) fn place(
    doc: &WordDocument,
    passages: &[Passage<'_>],
    outlines: &[Outline<'_>],
    used: &BTreeSet<usize>,
    notes: &Notes,
    changes: &mut Vec<Change>,
) -> (Vec<Vec<Edit>>, usize) {
    let mut out: Vec<Vec<Edit>> = outlines.iter().map(|_| vec![]).collect();
    let mut left = 0;
    // The unit of each passage of a chapter.
    let mut owner: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (c, o) in outlines.iter().enumerate() {
        for (u, unit) in o.units.iter().enumerate() {
            owner.extend(unit.parts.iter().map(|p| (p.id(), (c, u))));
        }
    }
    let unit = |(c, u): (usize, usize)| &outlines[c].units[u];
    let open =
        |at: (usize, usize)| unit(at).alive() && unit(at).role() != "footnote" && !outlines[at.0].original.is_empty();
    let mut marks: Vec<_> = passages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((p.record?.place.from, i)))
        .filter(|(_, i)| owner.get(passages[*i].id()).is_none_or(|&at| unit(at).alive()))
        .collect();
    marks.sort_unstable();
    let containers: BTreeSet<_> = marks.iter().filter_map(|m| Some(passages[m.1].record?.place.container)).collect();
    let mut groups: BTreeMap<(usize, usize, Side), Vec<&Loose>> = BTreeMap::new();
    // Whether a table holds a text of the book, or only what the writer
    // printed. One that holds neither was made in the file.
    let mut tables: BTreeMap<usize, bool> = BTreeMap::new();
    for p in passages {
        if let Some(table) = p.record.and_then(|r| r.place.table) {
            *tables.entry(table).or_default() |= p.kind() != "generated";
        }
    }
    let mut made: BTreeMap<usize, (usize, usize, Vec<String>)> = BTreeMap::new();
    for (i, l) in doc.review.loose.iter().enumerate() {
        let place = &l.record.place;
        if used.contains(&i) || !containers.contains(&place.container) || doc.listed(&place.style) {
            continue;
        }
        let table = place.table.map(|t| tables.get(&t).copied());
        if table == Some(Some(false)) {
            continue;
        }
        let at = marks.partition_point(|m| m.0 < place.from);
        let place_of = |i: usize| passages[i].record.map(|r| &r.place);
        let prev = at.checked_sub(1).map(|k| marks[k].1);
        let next = marks.get(at).map(|m| m.1).filter(|&i| place_of(i).is_some_and(|p| p.note.is_none()));
        let text = markdown(&l.record, notes);
        if text.is_empty() {
            left += 1;
            continue;
        }
        // A table of the book is a resource, and its rows are not written.
        let same = |i: &usize| place.table.is_some() && place_of(*i).is_some_and(|p| p.table == place.table);
        if let Some(i) = prev
            .into_iter()
            .chain(next)
            .filter(same)
            .find(|&i| passages[i].role() == "cell" || passages[i].f["target"]["field"] == "cell")
        {
            let target = &passages[i].f["target"];
            let resource = target["resourceId"].as_str().map(|id| {
                let n = |k: &str| target[k].as_u64().unwrap_or_default() as usize;
                ResourceTarget::new(id, ResourceField::Cell { row: n("row"), column: n("col") })
            });
            let zero = Offset::default();
            changes.push(Change {
                chapter: String::new(),
                resource,
                start: zero,
                end: zero,
                before: String::new(),
                after: text,
                kind: ChangeKind::Paragraph,
                status: ChangeStatus::Rejected,
                citation: None,
                citation_part: None,
                reason: Some("table-row"),
            });
            continue;
        }
        let first = next.is_some() && (prev.is_none() || l.section);
        let own = |i: usize| owner.get(passages[i].id()).copied().filter(|&at| open(at));
        let forward = |from: usize| (from..passages.len()).find_map(own);
        let back = |from: usize| (0..from).rev().find_map(own);
        let anchor = if first {
            next.and_then(forward).map(|a| (a, Side::Before))
        } else if let Some(p) = prev {
            own(p).map(|a| (a, Side::After)).or_else(|| {
                // Beside a caption or a label: before the text that follows,
                // unless that opens another chapter.
                let (behind, ahead) = (back(p), forward(p + 1));
                let same = behind.is_none_or(|b| ahead.is_some_and(|a| a.0 == b.0));
                ahead.filter(|_| same).map(|a| (a, Side::Before)).or(behind.map(|b| (b, Side::After)))
            })
        } else {
            None
        };
        let Some((at, side)) = anchor else {
            left += 1;
            continue;
        };
        let role = unit(at).role();
        if table == Some(None) {
            let t = made.entry(place.table.unwrap_or_default());
            t.or_insert_with(|| (at.0, unit(at).range.end, vec![])).2.push(text);
            continue;
        }
        if place.note.is_some() || role.starts_with("comic:") || role == "figure:label" {
            let reason = if place.note.is_some() { "note-paragraph" } else { "unplaced" };
            let end = unit(at).range.end;
            let issue = Some(Issue::Rejected(reason, String::new()));
            out[at.0].push(Edit { at: end..end, text, kind: ChangeKind::Paragraph, citation: None, issue });
            continue;
        }
        groups.entry((at.0, at.1, side)).or_default().push(l);
    }
    for (c, end, cells) in made.into_values() {
        let issue = Some(Issue::Rejected("table-added", String::new()));
        out[c].push(Edit { at: end..end, text: cells.join(" | "), kind: ChangeKind::Paragraph, citation: None, issue });
    }
    for ((c, u, side), list) in groups {
        let (o, unit) = (&outlines[c], &outlines[c].units[u]);
        let s = &o.original;
        let mut depth = unit.role().rsplit(':').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
        // The ones in the container of the passage, then the ones outside.
        let mut spots: BTreeMap<usize, String> = BTreeMap::new();
        let mut inside = true;
        let start = line_start(s, unit.range.start);
        let mut line = source::text(&s[start..line_end(s, start)]);
        if side == Side::After {
            for l in list {
                inside &= within(l, unit);
                let kind = doc.kind(l);
                let (lead, sep) = shape(kind, &line, &s[..start], depth, side);
                let text = markdown(&l.record, notes);
                let text = if kind == Kind::Plain { guard(&text) } else { text };
                spots.entry(after(o, unit, inside)).or_default().push_str(&format!("{sep}{lead}{text}"));
                line = format!("{lead}{text}");
                depth = if let Kind::Item { level, .. } = kind { level } else { 0 };
            }
        } else {
            let from = list.iter().position(|l| within(l, unit)).unwrap_or(list.len());
            for (k, l) in list.iter().enumerate() {
                let kind = doc.kind(l);
                let (lead, sep) = shape(kind, &line, &[], depth, side);
                let text = markdown(&l.record, notes);
                let text = if kind == Kind::Plain { guard(&text) } else { text };
                spots.entry(before(o, unit, k >= from)).or_default().push_str(&format!("{lead}{text}{sep}"));
            }
        }
        for (at, text) in spots {
            out[c].push(Edit { at: at..at, text, kind: ChangeKind::Paragraph, citation: None, issue: None });
        }
    }
    (out, left)
}
