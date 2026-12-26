//! Brackets that the layout adds around book titles and folded notes. They
//! belong to the line and occupy no position of the source.
use super::{Input, Line};
use crate::{
    CharacterStyle, ParagraphStyle,
    markup::{Span, Text},
    style::annotations::{BOOK, FOLD, FOLD_CLOSE, FOLD_OPEN, KUNTEN},
};
use postext_measure::{cjk::notes::Note, rich::tokenize::NATIVE_FONT_SLOTS};
use std::ops::Range;
use std::sync::Arc;

/// A bracket still to be placed, before or after a position of the text.
pub(super) struct Bracket {
    pub at: usize,
    pub closes: bool,
    place: Place,
    text: Arc<str>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// Round a title in the text.
    Text,
    /// Round a folded note, in its color.
    Note,
    /// Round a title inside a note, as part of its rows.
    Row,
}

/// A bracket in the units of the prepared paragraph.
#[derive(Clone)]
pub(super) struct Inserted {
    pub units: Range<usize>,
    pub place: Place,
}

/// Position, whether it is a note, and the bracket that closes it.
type Passage = (usize, bool, Arc<str>);

fn place(note: bool, outer: &[Passage]) -> Place {
    match note {
        true => Place::Note,
        false if outer.iter().any(|p| p.1) => Place::Row,
        false => Place::Text,
    }
}

fn close(out: &mut Vec<Bracket>, open: &mut Vec<Passage>, keep: usize, at: usize) {
    while open.len() > keep
        && let Some((_, note, text)) = open.pop()
    {
        out.push(Bracket { at, closes: true, place: place(note, open), text });
    }
}

/// What a text asks of its preparation, read once for all its lines.
pub(super) struct Passages<'a> {
    /// Styles that need their own type.
    pub named: Vec<crate::style::SlotType<'a>>,
    /// Whether it has titles, folded notes or kanbun marks.
    pub marked: bool,
    /// Whether it has notes in two rows.
    pub folds: bool,
}

impl<'a> Passages<'a> {
    pub fn read(text: &'a Text, style: &'a ParagraphStyle) -> Self {
        let has = |keys: &[&str]| {
            text.spans.iter().any(|s| !s.attrs.is_empty() && keys.iter().any(|&k| s.attrs.contains_key(k)))
        };
        let marked = style.annotations.is_some() && has(&[BOOK, FOLD, KUNTEN]);
        let folds = marked && has(&[FOLD]);
        Self { named: style.character_groups(text, folds), marked, folds }
    }
    /// The same text when its marks have no effect.
    pub fn unmarked(text: &'a Text, style: &'a ParagraphStyle) -> Self {
        Self { named: style.character_groups(text, false), marked: false, folds: false }
    }
    /// Whether an interval has a note or kanbun marks, which only the
    /// composer of cells can set, whatever the script around them.
    pub fn cells(&self, text: &Text, range: Range<usize>) -> bool {
        self.marked
            && text.spans[text.spans.partition_point(|s| s.range.end <= range.start)..]
                .iter()
                .take_while(|s| s.range.start < range.end)
                .any(|s| s.attrs.contains_key(FOLD) || s.attrs.contains_key(KUNTEN))
    }
}

/// The brackets inside an interval of a text, in logical order.
pub(super) fn brackets(text: &Text, style: &ParagraphStyle, range: Range<usize>) -> Vec<Bracket> {
    let mut out = vec![];
    let Some(rules) = style.annotations.as_deref() else { return out };
    let mut open: Vec<Passage> = vec![];
    let mut wanted: Vec<(usize, bool)> = vec![];
    // The run before the interval tells what is open at its start.
    let first = text.spans.partition_point(|s| s.range.end <= range.start).saturating_sub(1);
    let mut last = 0;
    let mut ended = false;
    for s in &text.spans[first..] {
        wanted.clear();
        if !rules.titles.is_empty() {
            let ids = s.attrs.get(BOOK).map_or("", String::as_str).split('/');
            wanted.extend(ids.filter_map(|id| id.parse().ok()).map(|id| (id, false)));
        }
        if let Some(id) = s.attrs.get(FOLD).and_then(|id| id.parse().ok()) {
            wanted.push((id, true));
        }
        wanted.sort_unstable();
        let same = open.iter().zip(&wanted).take_while(|(a, b)| (a.0, a.1) == **b).count();
        close(&mut out, &mut open, same, last);
        ended = s.range.start >= range.end;
        if ended {
            break;
        }
        for &(id, note) in &wanted[same..] {
            let own =
                |key: &str, preset: &Arc<str>| s.attrs.get(key).map_or_else(|| preset.clone(), |v| v.as_str().into());
            let (first, second) = if note {
                (own(FOLD_OPEN, &rules.enclose.0), own(FOLD_CLOSE, &rules.enclose.1))
            } else {
                let depth = open.iter().filter(|o| !o.1).count();
                rules.titles[depth.min(rules.titles.len() - 1)].clone()
            };
            out.push(Bracket { at: s.range.start, closes: false, place: place(note, &open), text: first });
            open.push((id, note, second));
        }
        last = s.range.end;
    }
    if !ended {
        close(&mut out, &mut open, 0, last);
    }
    out.retain(|b| {
        let inside = if b.closes { b.at > range.start && b.at <= range.end } else { range.contains(&b.at) };
        inside && !b.text.is_empty()
    });
    out
}

/// The brackets of the titles in a text that a list repeats outside its
/// paragraph, with their positions.
pub(crate) fn titled(text: &Text, style: &ParagraphStyle) -> Vec<(usize, Arc<str>)> {
    if style.annotations.is_none() || !text.spans.iter().any(|s| s.attrs.contains_key(BOOK)) {
        return vec![];
    }
    let mut all = brackets(text, style, 0..text.units());
    all.retain(|b| b.place != Place::Note);
    all.into_iter().map(|b| (b.at, b.text)).collect()
}

/// A bracket that a line has and its text has not.
pub(crate) struct Added {
    /// Its place in the text of the line.
    pub units: Range<usize>,
    /// Whether it is in the rows of a folded note.
    pub row: bool,
    /// A character of the passage that it encloses.
    pub inside: usize,
}

/// The brackets that the layout added to a line, in logical order.
pub(crate) fn added(text: &Text, style: &ParagraphStyle, line: &Line) -> Vec<Added> {
    let spans = text.spans[text.spans.partition_point(|s| s.range.end <= line.plain.start)..].iter();
    let marked = |s: &Span| !s.attrs.is_empty() && (s.attrs.contains_key(BOOK) || s.attrs.contains_key(FOLD));
    if style.annotations.is_none() || !spans.take_while(|s| s.range.start < line.plain.end).any(marked) {
        return vec![];
    }
    let units: Vec<u16> = line.text.encode_utf16().collect();
    let mut out = vec![];
    let mut more = usize::from(line.repeated_hyphen);
    for b in brackets(text, style, line.plain.clone()) {
        let place = text.original(b.at).unwrap_or(0);
        let hidden = line.invisible.iter().filter(|r| r.start < place).count();
        let Some(start) = (b.at + more).checked_sub(line.plain.start + hidden) else { continue };
        let own: Vec<u16> = b.text.encode_utf16().collect();
        if units.get(start..start + own.len()) == Some(&own) {
            let inside = b.at - usize::from(b.closes);
            out.push(Added { units: start..start + own.len(), row: b.place == Place::Row, inside });
            more += own.len();
        }
    }
    out
}

impl Input {
    pub(super) fn insert(&mut self, bracket: &Bracket) {
        let start = self.units.len();
        self.units.extend(bracket.text.encode_utf16());
        self.map.resize(self.units.len(), bracket.at as u32);
        self.inserted.push(Inserted { units: start..self.units.len(), place: bracket.place });
    }

    /// The added bracket at a position, if there is one.
    pub(super) fn bracket(&self, at: usize) -> Option<&Inserted> {
        self.inserted.get(self.inserted.partition_point(|b| b.units.end <= at)).filter(|b| b.units.contains(&at))
    }

    /// First unit of the character at a position of the text.
    pub(super) fn unit(&self, plain: usize) -> usize {
        let mut at = self.map.partition_point(|&v| (v as usize) < plain);
        while let Some(b) = self.bracket(at) {
            at = b.units.end;
        }
        at
    }

    /// The named style of a run, or the type of a note in two rows.
    pub(super) fn character<'a>(&self, style: &'a ParagraphStyle, span: &Span) -> Option<&'a CharacterStyle> {
        match style.fold(span) {
            Some(fold) => self.folds.then_some(fold),
            None => style.character(span),
        }
    }

    /// Spans for units outside the text spans. An added bracket takes the
    /// type of the text around the note or title, not that of its words.
    pub(super) fn gap(&mut self, range: Range<usize>, fold: Option<usize>) {
        let mut at = range.start;
        while at < range.end {
            let bracket = self.bracket(at).cloned();
            let next = self.inserted.get(self.inserted.partition_point(|b| b.units.start <= at)).map(|b| b.units.start);
            let end = bracket.as_ref().map(|b| b.units.end).or(next).map_or(range.end, |end| end.min(range.end));
            self.span(at..end, false, false);
            if bracket.is_some_and(|b| b.place == Place::Row)
                && let (Some(i), Some(s)) = (fold, self.spans.last_mut())
            {
                s.font_slot += (NATIVE_FONT_SLOTS * (i + 1)) as u8;
            }
            at = end;
        }
    }

    /// Records the clusters of the added brackets, the titles marked with a
    /// line and the folded notes.
    pub(super) fn annotate(&mut self, text: &Text, lined: bool) {
        if !self.inserted.is_empty() {
            if self.clusters.is_empty() {
                self.clusters.extend(1..=self.units.len() as u32);
            } else {
                for b in &self.inserted {
                    self.clusters.extend(b.units.clone().map(|u| u as u32 + 1));
                    self.clusters.push(b.units.start as u32);
                }
                self.clusters.retain(|&end| end > 0);
                self.clusters.sort_unstable();
                self.clusters.dedup();
            }
        }
        let (first, end) = (self.map[0] as usize, self.map[self.units.len()] as usize);
        let mut id = None;
        let mut title = None;
        for s in &text.spans[text.spans.partition_point(|s| s.range.end <= first)..] {
            if s.range.start >= end {
                break;
            }
            let own = s.attrs.get(FOLD);
            let (from, to) = (self.unit(s.range.start), self.map.partition_point(|&v| (v as usize) < s.range.end));
            let (mut from, mut to) = (from, to.min(self.units.len()));
            if lined && from < to {
                let own = s.attrs.get(BOOK).map(|ids| ids.rsplit('/').next().unwrap_or_default());
                match self.titles.last_mut().filter(|_| own == title) {
                    Some(last) if own.is_some() => last.1 = to as u32,
                    _ if own.is_some() => self.titles.push((from as u32, to as u32)),
                    _ => (),
                }
                title = own;
            }
            if !self.folds {
                continue;
            }
            if own.is_some() && from < to {
                let bracket =
                    |at: Option<usize>, place| at.and_then(|at| self.bracket(at)).filter(|b| b.place == place);
                while let Some(b) = bracket(from.checked_sub(1), Place::Row) {
                    from = b.units.start;
                }
                while let Some(b) = bracket(Some(to), Place::Row) {
                    to = b.units.end;
                }
                let close = bracket(Some(to), Place::Note).map_or(to, |b| b.units.end) as u32;
                let open = bracket(from.checked_sub(1), Place::Note).map_or(from, |b| b.units.start) as u32;
                let (from, to) = (from as u32, to as u32);
                match self.notes.last_mut() {
                    Some(note) if own == id => (note.end, note.close) = (to, close),
                    _ => self.notes.push(Note { open, start: from, end: to, close }),
                }
            }
            id = own;
        }
    }
}
