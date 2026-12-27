//! Marks and readings between the lines of ideographs that the leading has
//! no room for.
use crate::{Inline, LineMarkKind, Rect, RubyPosition, Snapshot, SourceRange, vdt::*};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What has no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum InterlinearKind {
    /// Emphasis dots, and lines beside names and titles.
    Marks,
    /// Readings, and note calls over the line.
    Readings,
    /// Reading marks of kanbun.
    Kunten,
}

impl InterlinearKind {
    /// The name of the finding in the 1.x report.
    pub fn code(self) -> &'static str {
        match self {
            Self::Marks => "cjkMarksExceedLeading",
            Self::Readings => "rubyExceedsLeading",
            Self::Kunten => "kuntenExceedsLeading",
        }
    }
}

/// A paragraph, or a text of a figure or table, to set with more leading.
#[derive(Clone, Debug, PartialEq)]
pub struct InterlinearNotice {
    /// What has no room.
    pub kind: InterlinearKind,
    /// The first line, or the one whose upper gap is too small.
    pub text: Arc<str>,
    /// The gap between the lines, in ems of the text.
    pub gap_em: f64,
    /// The gap that the marks need.
    pub needed_em: f64,
    /// The part of the paragraph on the page. A floated object has none.
    pub source: Option<SourceRange>,
    /// Zero-based physical page.
    pub page: usize,
}

/// The em box of the text over and under its alphabetic baseline.
const OVER: f64 = 0.88;
const UNDER: f64 = 0.12;
const CENTRAL: f64 = OVER - 0.5;

/// How far something goes past the text on one side, and what does.
#[derive(Clone, Copy)]
struct Side {
    past: f64,
    kind: InterlinearKind,
}
impl Side {
    const NONE: Self = Self { past: 0., kind: InterlinearKind::Marks };

    fn extend(&mut self, past: f64, kind: InterlinearKind) {
        if past > self.past + 1e-9 {
            *self = Self { past, kind };
        } else if kind == InterlinearKind::Readings && past > 1e-9 {
            self.kind = kind;
        }
    }
}

/// What one line sets outside its text.
struct Reach {
    head: Side,
    foot: Side,
    /// Ems that each kind asks for by itself.
    needs: [f64; 3],
}

fn zhuyin(text: &str) -> bool {
    text.contains(|c| matches!(c, '\u{3100}'..='\u{312f}' | '\u{31a0}'..='\u{31bf}'))
}

fn size(runs: &[crate::GlyphRun]) -> f64 {
    runs.iter().map(|r| r.size).fold(0., f64::max)
}

impl Reach {
    /// The line with its em, and the sizes of the note calls over it.
    fn of(placed: &PlacedLine, em: f64, calls: &[f64]) -> Self {
        use InterlinearKind::*;
        let line = &placed.line;
        let (top, bottom) = (-OVER * em, UNDER * em);
        let (mut head, mut foot) = (Side::NONE, Side::NONE);
        for mark in line.marks().iter().filter(|m| matches!(m.kind, LineMarkKind::Emphasis | LineMarkKind::Sideline)) {
            let Rect { x, y, .. } = mark.bounds;
            let (over, under) = if line.writing.vertical() {
                (mark.bounds.right() - line.baseline - em / 2., line.baseline - em / 2. - x)
            } else {
                (line.baseline + top - y, mark.bounds.bottom() - line.baseline - bottom)
            };
            head.extend(over, Marks);
            foot.extend(under, Marks);
        }
        let sides = line.mark_sides();
        let marks = [0., 0.5, 0.625][sides.into_iter().filter(|s| *s).count()];
        let mut need: f64 = 0.;
        for &call in calls {
            head.extend(call, Readings);
            need = need.max(call);
        }
        for reading in line.readings().iter().filter(|r| r.position != RubyPosition::Right) {
            let mut own: f64 = 0.;
            for part in reading.runs.iter().filter(|p| !p.line.runs.is_empty()) {
                let em = size(&part.line.runs);
                let (low, high) = if part.upright {
                    let (axis, half) = (part.dy - CENTRAL * em, part.line.advance / 2.);
                    (axis - half, axis + half)
                } else {
                    (part.dy - OVER * em, part.dy + UNDER * em)
                };
                head.extend(top - low, Readings);
                foot.extend(high - bottom, Readings);
                own = own.max(if zhuyin(&reading.text) {
                    em * if reading.text.contains(['ˊ', 'ˇ', 'ˋ', 'ˉ']) { 1.75 } else { 1. }
                } else if reading.position == RubyPosition::Under {
                    em
                } else {
                    top - low
                });
            }
            need = need.max(own);
        }
        let mut kunten: f64 = 0.;
        for part in line.kunten().iter().filter(|_| !line.runs.is_empty()).flat_map(|k| k.marks.runs.iter()) {
            let em = size(&part.line.runs);
            let (over, under) = (top - part.dy + OVER * em, part.dy + UNDER * em - bottom);
            head.extend(over, Kunten);
            foot.extend(under, Kunten);
            kunten = kunten.max(over).max(under);
        }
        Self { head, foot, needs: [marks, need / em, kunten / em] }
    }
}

/// A line among those of its column.
struct Row {
    group: usize,
    text: Arc<str>,
    em: f64,
    baseline: f64,
    reach: Reach,
}

/// The lines of one text.
struct Group {
    height: f64,
    /// Place across the lines.
    from: f64,
    to: f64,
    source: Option<SourceRange>,
    page: usize,
    /// What makes it the same text as another part.
    key: (usize, usize, usize),
}

fn marked(line: &crate::Line) -> bool {
    let decor = line.runs.iter().any(|r| r.decor.is_some());
    decor || !line.readings().is_empty() || !line.kunten().is_empty()
}

#[derive(Default)]
struct Scan {
    groups: Vec<Group>,
    /// By page and column. Each text of a figure is a column of its own.
    columns: BTreeMap<(usize, usize, usize), Vec<Row>>,
}

impl Scan {
    fn page(&mut self, book: &Snapshot, page: &Page) {
        let over = |f: &Fragment| crate::tree::style_of(book, f).note_marker.as_ref().is_some_and(|m| m.over);
        let axes = page.flow_axes(&book.styles().page);
        for (at, f) in page.fragments.iter().enumerate() {
            let band = page.heading_band(at);
            if f.callout.is_some() || band.is_some_and(|b| !b.opener) {
                continue;
            }
            let lines = band.map_or(&f.lines, |b| &b.ordinary);
            let calls = |l: &PlacedLine| -> Vec<f64> {
                let spans = book.line_text(f, l.role).map_or(&[][..], |t| &t.spans);
                let call = |r: &&crate::GlyphRun| {
                    r.span.and_then(|i| spans.get(i as usize)).is_some_and(|s| matches!(s.role, Inline::Footnote(_)))
                };
                l.line.runs.iter().filter(|r| !r.glyphs.is_empty()).filter(call).map(|r| r.size).collect()
            };
            let letter = |l: &PlacedLine| matches!(l.role, LineRole::Initial | LineRole::Hanging);
            let mut own: Vec<&PlacedLine> = lines.iter().filter(|l| l.role.is_text() && !letter(l)).collect();
            let object = f.object.is_some();
            if object {
                own = lines
                    .iter()
                    .filter(|l| matches!(l.role, LineRole::Cell(..) | LineRole::Caption | LineRole::ResourceNote))
                    .collect();
            }
            let has_calls = over(f);
            let shows = |l: &PlacedLine| marked(&l.line) || !object && has_calls && !calls(l).is_empty();
            if !own.iter().any(|l| shows(l)) {
                continue;
            }
            let whole = axes.bounds(f.transform.bounds(f.bounds));
            for (n, part) in own.chunk_by(|a, b| !object || a.role == b.role).enumerate() {
                let kunten_only =
                    |l: &&PlacedLine| l.line.readings().is_empty() && !l.line.runs.iter().any(|r| r.decor.is_some());
                if object && part.iter().all(kunten_only) {
                    continue;
                }
                let em = if object {
                    size(&part[0].line.runs.iter().filter(|r| !r.script_size).cloned().collect::<Vec<_>>())
                } else {
                    crate::tree::style_of(book, f).text.size
                };
                if em <= 0. {
                    continue;
                }
                let source = if object {
                    book.source(f.block).filter(|_| !f.floating)
                } else if band.is_some() {
                    let ends = book.exchange_line_source(f, part[0]);
                    let ends = ends.zip(book.exchange_line_source(f, part[part.len() - 1]));
                    ends.map(|(a, b)| SourceRange { end: b.end, ..a })
                } else if f.first_line == 0 && f.last {
                    book.source(f.block)
                } else {
                    book.piece_source(f)
                };
                let key = match (source, object) {
                    (Some(s), false) => (s.chapter, s.start.utf16, usize::MAX),
                    _ => (page.index, at, n),
                };
                let column = if object { (page.index, at, n + 1) } else { (page.index, f.column, 0) };
                let group = self.groups.len();
                self.groups.push(Group {
                    height: part[0].line.height,
                    from: whole.x,
                    to: whole.right(),
                    source,
                    page: page.index,
                    key,
                });
                let rows = self.columns.entry(column).or_default();
                rows.extend(part.iter().map(|l| Row {
                    group,
                    text: book.exchange_line_text(f, l).into(),
                    em,
                    baseline: l.exchange_bounds(axes).y + l.exchange_baseline(book.fonts()),
                    reach: Reach::of(l, em, &if has_calls { calls(l) } else { vec![] }),
                }));
            }
        }
    }

    fn read(self) -> Vec<InterlinearNotice> {
        use InterlinearKind::*;
        let Self { groups, columns } = self;
        let mut out = vec![];
        let mut told = BTreeSet::new();
        let round = |n: f64| (n * 1000.).round() / 1000.;
        let mut tell = |kind, row: &Row, gap: f64, need: f64| {
            let group = &groups[row.group];
            if told.insert((kind, group.key)) {
                let (gap_em, needed_em) = (round(gap), round(need));
                let (text, source, page) = (row.text.clone(), group.source, group.page);
                out.push(InterlinearNotice { kind, text, gap_em, needed_em, source, page });
            }
        };
        for part in columns.values().flat_map(|rows| rows.chunk_by(|a, b| a.group == b.group)) {
            let first = &part[0];
            let gap = groups[first.group].height / first.em - 1.;
            for (i, kind) in [Marks, Readings, Kunten].into_iter().enumerate() {
                let need = part.iter().map(|r| r.reach.needs[i]).fold(0., f64::max);
                if need > 0. && gap < need - 1e-6 {
                    tell(kind, first, gap, need);
                }
            }
        }
        // Two lines share the gap between them.
        for rows in columns.values() {
            for (i, b) in rows.iter().enumerate().skip(1) {
                let above = |a: &&Row| {
                    let (one, two) = (&groups[a.group], &groups[b.group]);
                    a.baseline < b.baseline - 1e-3 && one.to > two.from + 1e-3 && two.to > one.from + 1e-3
                };
                let near: Vec<&Row> = if rows[i - 1].group == b.group {
                    vec![&rows[i - 1]]
                } else {
                    let low = rows[..i].iter().filter(above).map(|a| a.baseline).fold(f64::NEG_INFINITY, f64::max);
                    rows[..i].iter().rev().filter(above).filter(|a| a.baseline >= low - 1e-3).collect()
                };
                for a in near {
                    let need = a.reach.foot.past + b.reach.head.past;
                    let gap = (b.baseline - OVER * b.em) - (a.baseline + UNDER * a.em);
                    if need <= 0. || need <= gap + 1e-6 {
                        continue;
                    }
                    let kinds = [a.reach.foot.kind, b.reach.head.kind];
                    let kind = [Readings, Kunten].into_iter().find(|k| kinds.contains(k)).unwrap_or(Marks);
                    tell(kind, b, gap / b.em, need / b.em);
                }
            }
        }
        out
    }
}

impl Snapshot {
    /// Texts whose marks, readings or note calls touch the next line: first
    /// those that need more room by themselves, then those that share a gap
    /// with the line over them.
    pub fn interlinear_notices(&self) -> Vec<InterlinearNotice> {
        let mut scan = Scan::default();
        self.pages().for_each(|page| scan.page(self, page));
        scan.read()
    }
}
