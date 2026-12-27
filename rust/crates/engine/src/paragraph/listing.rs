//! Source listings use the shared shaper and a distinct line breaker.
//! Newlines, indentation, unexpanded tabs and blank rows are addressable.
//! Neither decoration nor wrapping may write to the source string.
mod syntax;
use super::{
    Composer, Context, Faces, Input, Line, ListingLine, Paragraph,
    ink::{LineSpec, Piece},
};
use crate::utf16::Utf16 as _;
use crate::{
    Block, CancellationToken, Color, Error, ParagraphStyle, Result, Styles,
    style::{Explain, dim},
};
use serde_json::Value;
use std::{collections::BTreeMap, ops::Range, sync::Arc};
use syntax::Syntax;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) struct Options<'a> {
    pub block: &'a Block,
    pub styles: &'a Styles,
    pub cancel: &'a CancellationToken,
}

struct Policy<'a> {
    syntax: &'a Syntax,
    numbered: bool,
    first: i64,
    gap: f64,
    gutter: f64,
    tabs: usize,
    clip: bool,
    scale: f64,
    measure: f64,
    hang: f64,
    marker: Option<Arc<Line>>,
    highlights: Vec<Range<usize>>,
    color: Color,
    labels: ParagraphStyle,
    badges: Badges,
    cancel: &'a CancellationToken,
}

fn highlights(attr: &str) -> Vec<Range<usize>> {
    let mut ranges: Vec<_> = attr
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|s| {
            let (a, b) = s.split_once('-').unwrap_or((s, s));
            let a = a.parse::<usize>().ok()?;
            let b = b.parse::<usize>().ok()?;
            let first = a.min(b);
            Some(first..a.max(b).saturating_add(1).min(first.saturating_add(10_000)))
        })
        .collect();
    ranges.sort_unstable_by_key(|r| r.start);
    let mut union: Vec<Range<usize>> = Vec::new();
    for r in ranges {
        if let Some(last) = union.last_mut()
            && last.end >= r.start
        {
            last.end = last.end.max(r.end);
        } else {
            union.push(r);
        }
    }
    union
}

/// Whether the rows carry numbers, and the first of them.
fn numbering(block: &Block, cfg: &Value) -> (bool, i64) {
    let attrs = &block.attrs;
    let start = attrs.get("start").and_then(|v| v.trim().parse::<i64>().ok());
    let numbered = ["lineNumbers", "linenumbers", "numbered"]
        .iter()
        .find_map(|k| attrs.get(*k))
        .map_or(start.is_some() || cfg["lineNumbers"] == true, |v| {
            !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "off" | "no" | "0")
        });
    (numbered, start.unwrap_or(1))
}

/// The rows with callouts and their numbers. A range of rows is marked
/// once, on its first one.
pub(crate) fn marks(block: &Block) -> impl Iterator<Item = (usize, u64)> {
    let marks = block.model.as_deref().and_then(|m| m["callouts"].as_array()).into_iter().flatten();
    marks
        .filter_map(|m| Some((m["line"].as_u64()? as usize, m["numbers"].as_array()?)))
        .flat_map(|(row, numbers)| numbers.iter().filter_map(Value::as_u64).map(move |n| (row, n)))
}

/// A row of a listing for a medium that breaks the lines itself.
#[cfg(feature = "publication")]
pub(crate) struct SourceRow<'a> {
    pub number: Option<i64>,
    pub highlight: bool,
    pub callouts: Vec<u64>,
    /// Words with their ink, and whether they are bold and italic.
    pub runs: Vec<(&'a str, Color, bool, bool)>,
}

#[cfg(feature = "publication")]
pub(crate) fn rows<'a>(block: &'a Block, styles: &Styles) -> Vec<SourceRow<'a>> {
    let cfg = &styles.settings["codeStyle"];
    let (numbered, first) = numbering(block, cfg);
    let syntax = Syntax::new(block, cfg, styles.code.text.color);
    let marked = block.attrs.get("highlight").map_or_else(Vec::new, |v| highlights(v));
    let explained = styles.body.callout_numbers.explain == Explain::Markers;
    let mut byte = 0;
    let mut rows = Vec::new();
    for (row, raw) in block.text.value.split('\n').enumerate() {
        let runs = syntax.inked(raw, byte).map(|(s, color, slot)| (s, color, slot & 1 != 0, slot & 2 != 0)).collect();
        byte += raw.len() + 1;
        rows.push(SourceRow {
            number: numbered.then(|| first.saturating_add(row as i64)),
            highlight: marked.iter().any(|r| r.contains(&(row + 1))),
            callouts: marks(block).filter(|m| explained && m.0 == row).map(|m| m.1).collect(),
            runs,
        });
    }
    rows
}

fn color(v: &Value, default: &str) -> Color {
    v["hex"].as_str().and_then(Color::from_hex).unwrap_or_else(|| Color::from_hex(default).unwrap())
}
fn wide(s: &str) -> bool {
    s.chars().any(|c|matches!(c,'ᄀ'..='ᅟ'|'⺀'..='〾'|'ぁ'..='㏿'|'㐀'..='䶿'|'一'..='鿿'|'ꀀ'..='꓏'|'가'..='힣'|'豈'..='﫿'|'︰'..='﹏'|'＀'..='｠'|'￠'..='￦'|'\u{20000}'..='\u{2ffff}'))
}
/// Down a vertical page code runs sideways, but its CJK characters stand.
fn turn(s: &str, vertical: bool) -> u8 {
    let stands = |c: char| postext_measure::cjk::classes::is_vertical_cell(c as u32);
    u8::from(vertical && !s.chars().next().is_some_and(stands))
}
/// The runs of `s` that are turned alike.
fn turned(mut s: &str, vertical: bool) -> impl Iterator<Item = (&str, u8)> {
    std::iter::from_fn(move || {
        let first = turn(s.graphemes(true).next()?, vertical);
        let end = if vertical {
            s.grapheme_indices(true).find(|(_, g)| turn(g, true) != first).map_or(s.len(), |(i, _)| i)
        } else {
            s.len()
        };
        let (run, rest) = s.split_at(end);
        s = rest;
        Some((run, first))
    })
}
fn label(worker: &mut Composer, text: &str, style: &ParagraphStyle) -> Result<Option<Arc<Line>>> {
    if text.is_empty() {
        return Ok(None);
    }
    Ok(worker.plain(text, style, 1e8)?.lines.first().cloned())
}
impl<'a> Policy<'a> {
    fn new(
        worker: &mut Composer,
        options: &Options<'a>,
        ctx: &Context<'_>,
        width: f64,
        syntax: &'a Syntax,
    ) -> Result<Self> {
        let cfg = &options.styles.settings["codeStyle"];
        let attrs = &options.block.attrs;
        let (numbered, first) = numbering(options.block, cfg);
        let mut labels = ctx.style.clone();
        labels.text.color = color(&cfg["lineNumberColor"], "#666666");
        if labels.writing.vertical() {
            // The numbers are turned like the code beside them.
            Arc::make_mut(&mut labels.cjk)["uprightDigits"] = 0.into();
        }
        let em = labels.text.size;
        let gap = dim(&cfg["lineNumberGap"], options.styles.page.dpi, em, em).max(0.);
        let gutter = if numbered {
            let last = first.saturating_add(ctx.text.value.matches('\n').count() as i64);
            let mut probe = "0".repeat(first.unsigned_abs().max(last.unsigned_abs()).to_string().len());
            if first < 0 {
                probe.push('-');
            }
            label(worker, &probe, &labels)?.map_or(0., |l| l.natural) + gap
        } else {
            0.
        };
        let measure = (width - gutter).max(1.);
        let cell = ctx.faces.space;
        let indent = cfg["wrapIndent"].as_f64().unwrap_or(2.).floor().max(0.) * cell;
        let mut marker = label(worker, cfg["wrapMarker"].as_str().unwrap_or("»"), &labels)?;
        let mut hang = indent;
        if let Some(line) = &mut marker {
            hang = hang.max(line.natural + cell / 2.);
            Arc::make_mut(line).offset = gutter;
        }
        Ok(Self {
            syntax,
            first,
            numbered,
            gutter,
            gap,
            measure,
            marker,
            hang: hang.min(measure / 2.),
            tabs: cfg["tabSize"].as_u64().unwrap_or(4).clamp(1, 1024) as usize,
            clip: cfg["overflow"] == "clip",
            scale: if cfg["overflow"] == "shrink" {
                cfg["minFontScale"].as_f64().unwrap_or(0.8).clamp(0.01, 1.)
            } else {
                1.
            },
            highlights: attrs.get("highlight").map_or_else(Vec::new, |v| highlights(v)),
            color: color(&cfg["highlightBackground"], "#fff4c2"),
            labels,
            badges: Badges::new(worker, options.block, ctx.style)?,
            cancel: options.cancel,
        })
    }
}

/// Numbers that stand beside rows with callouts. Their room is kept off
/// the measure of the code.
#[derive(Default)]
struct Badges {
    rows: BTreeMap<usize, (Vec<Arc<Line>>, f64)>,
    space: f64,
    gap: f64,
    /// Width of the column of numbers, unless they follow the code.
    column: Option<f64>,
}
impl Badges {
    fn new(worker: &mut Composer, block: &Block, style: &ParagraphStyle) -> Result<Self> {
        let look = &style.callout_numbers;
        if look.explain != Explain::Markers {
            return Ok(Self::default());
        }
        let mut rows = BTreeMap::<usize, (Vec<Arc<Line>>, f64)>::new();
        let space = Composer::callout_space(style);
        for (row, n) in marks(block) {
            let (lines, width) = rows.entry(row).or_default();
            let line = worker.callout_mark(n, true, style)?;
            *width += line.natural + if lines.is_empty() { 0. } else { space };
            lines.push(line);
        }
        if rows.is_empty() {
            return Ok(Self::default());
        }
        let widest = rows.values().fold(0_f64, |w, r| w.max(r.1));
        let gap = dim(&look.gap, style.dpi, style.text.size, style.text.size).max(0.);
        Ok(Self { rows, space, gap, column: (!look.after).then_some(widest) })
    }
    fn room(&self, row: usize) -> f64 {
        self.rows.get(&row).map_or(0., |r| self.gap + self.column.unwrap_or(r.1))
    }
    /// The numbers of a row whose code ends at `end` of `measure`.
    fn placed(&self, row: usize, gutter: f64, end: f64, measure: f64) -> Arc<[Arc<Line>]> {
        let Some((lines, _)) = self.rows.get(&row) else { return Arc::default() };
        let at = self.column.map_or(end + self.gap, |widest| measure - widest);
        let mut pen = gutter + end + (at - end).max(self.gap * 0.5);
        let mut set = lines.clone();
        for line in &mut set {
            Arc::make_mut(line).offset = pen;
            pen += line.natural + self.space;
        }
        set.into()
    }
}

struct Row {
    byte: usize,
    pieces: Vec<Piece>,
    width: f64,
    range: Range<usize>,
}
impl Row {
    fn new(
        worker: &mut Composer,
        ctx: &Context<'_>,
        policy: &Policy<'_>,
        raw: &str,
        start: usize,
        byte: usize,
    ) -> Result<Self> {
        let mut pieces = Vec::new();
        let mut width = 0.;
        let mut at = start;
        let mut col = 0;
        let tabs = raw.contains('\t');
        for (text, slot) in policy.syntax.spans(raw, byte) {
            for (i, s) in text.split('\t').enumerate() {
                if i > 0 {
                    let cells = policy.tabs - col % policy.tabs;
                    let w = cells as f64 * ctx.faces.space;
                    pieces.push(Piece::new(at..at + 1, 0, 0, true, w));
                    width += w;
                    at += 1;
                    col += cells;
                }
                if s.is_empty() {
                    continue;
                }
                if tabs {
                    col += s.graphemes(true).map(|g| 1 + usize::from(wide(g))).sum::<usize>();
                }
                for (s, rotation) in turned(s, ctx.style.writing.vertical()) {
                    let end = at + s.utf16_len();
                    let mut piece = Piece::new(at..end, slot, 0, false, 0.);
                    piece.rotation = rotation;
                    piece.width = worker.ink.measure(&mut worker.worker, ctx, &piece)?;
                    width += piece.width;
                    pieces.push(piece);
                    at = end;
                }
            }
        }
        if pieces.is_empty() {
            pieces.push(Piece::new(at..at, 0, 0, false, 0.));
        }
        Ok(Self { pieces, width, range: start..at, byte })
    }
}
struct Cell {
    byte: usize,
    at: usize,
    width: f64,
    space: bool,
    after: bool,
}
struct Setter<'a> {
    worker: &'a mut Composer,
    ctx: Context<'a>,
    policy: Policy<'a>,
    shrunk: Option<(f64, usize)>,
    output: Vec<Arc<Line>>,
}
impl Setter<'_> {
    fn push(
        &mut self,
        row: usize,
        mut run: Row,
        continued: bool,
        wrapped: bool,
        clipped: Option<Range<usize>>,
    ) -> Result<()> {
        let policy = &self.policy;
        let number = (!continued && policy.numbered).then(|| policy.first.saturating_add(row as i64));
        let marker = if let Some(n) = number {
            let mut value = label(self.worker, &n.to_string(), &policy.labels)?;
            if let Some(l) = &mut value {
                Arc::make_mut(l).offset = policy.gutter - policy.gap - l.natural;
            }
            value
        } else if continued {
            policy.marker.clone()
        } else {
            None
        };
        let start = run.range.start;
        if continued {
            run.pieces.insert(0, Piece::new(start..start, 0, 0, false, policy.hang));
            run.width += policy.hang;
        }
        let mut line = self.worker.ink.line(
            &mut self.worker.worker,
            &self.ctx,
            LineSpec {
                pieces: &run.pieces,
                width: policy.measure,
                indent: policy.gutter,
                natural: run.width,
                ratio: None,
                tracking: 0.,
                hyphenated: false,
                hard: !wrapped,
                last: true,
            },
        )?;
        let i = policy.highlights.partition_point(|r| r.end <= row + 1);
        let callouts =
            if wrapped { Arc::default() } else { policy.badges.placed(row, policy.gutter, run.width, policy.measure) };
        let highlight = policy.highlights.get(i).filter(|r| r.contains(&(row + 1))).map(|_| policy.color);
        let current = Arc::make_mut(&mut line);
        policy.syntax.paint(current, run.byte)?;
        current.source = self.ctx.text.original_range(run.range).ok_or(Error::InvalidPosition)?;
        current.listing = Some(Arc::new(ListingLine {
            row,
            continued,
            wrapped,
            number,
            clipped,
            highlight,
            label: marker,
            callouts,
            shrunk: self.shrunk,
        }));
        self.output.push(line);
        Ok(())
    }
    fn split(&mut self, row: usize, raw: &str, run: Row) -> Result<()> {
        let mut at = run.range.start;
        let mut tabs = run.pieces.iter().filter(|p| p.space);
        let mut cells = Vec::new();
        let mut byte = run.byte;
        for (span, slot) in self.policy.syntax.spans(raw, run.byte) {
            for g in span.graphemes(true) {
                if cells.len() % 1024 == 0 {
                    self.policy.cancel.check()?;
                }
                let end = at + g.utf16_len();
                let width = if g == "\t" {
                    tabs.next().ok_or(Error::InvalidPosition)?.width
                } else {
                    let mut piece = Piece::new(at..end, slot, 0, false, 0.);
                    piece.rotation = turn(g, self.ctx.style.writing.vertical());
                    self.worker.ink.measure(&mut self.worker.worker, &self.ctx, &piece)?
                };
                let space = g.contains(char::is_whitespace);
                cells.push(Cell {
                    byte,
                    at,
                    width,
                    space,
                    after: space || g.contains(|c: char| ",;.:)]}>/\\-=+*|&!?".contains(c)),
                });
                at = end;
                byte += g.len();
            }
        }
        let mut a = 0;
        while a < cells.len() {
            self.policy.cancel.check()?;
            let measure = (self.policy.measure - self.policy.badges.room(row)).max(1.);
            let room = if a == 0 { measure } else { (measure - self.policy.hang).max(self.ctx.faces.space) };
            let mut b = a;
            let mut width = 0.;
            while b < cells.len() && width + cells[b].width <= room + 0.01 {
                width += cells[b].width;
                b += 1;
            }
            if !self.policy.clip {
                b = b.max(a + 1);
                if b < cells.len()
                    && let Some(stop) = (a + 1..=b).rev().find(|&i| cells[i - 1].after && !cells[i].space)
                {
                    b = stop;
                }
            }
            let range = cells[a].at..cells.get(b).map_or(at, |c| c.at);
            let more = b < cells.len();
            let clipped = if self.policy.clip && more { self.ctx.text.original_range(range.end..at) } else { None };
            let mut pieces = Vec::new();
            let mut natural = 0.;
            let first = run.pieces.partition_point(|p| p.units.end <= range.start);
            for p in &run.pieces[first..] {
                if p.units.start >= range.end {
                    break;
                }
                let mut piece = p.clone();
                if p.units.start < range.start || p.units.end > range.end {
                    piece.units = p.units.start.max(range.start)..p.units.end.min(range.end);
                    piece.width = self.worker.ink.measure(&mut self.worker.worker, &self.ctx, &piece)?;
                }
                natural += piece.width;
                pieces.push(piece);
            }
            if pieces.is_empty() {
                pieces.push(Piece::new(range.clone(), 0, 0, false, 0.));
            }
            self.push(
                row,
                Row { pieces, width: natural, range, byte: cells[a].byte },
                a > 0,
                more && !self.policy.clip,
                clipped,
            )?;
            if self.policy.clip {
                break;
            }
            a = b;
        }
        Ok(())
    }
}

impl Composer {
    pub(crate) fn listing(&mut self, options: &Options<'_>, style: &ParagraphStyle, width: f64) -> Result<Paragraph> {
        let text = &options.block.text;
        if text.units() > 16 * 1024 * 1024 {
            return Err(Error::Limit("listing units"));
        }
        let mut input = Input::default();
        input.units.extend(text.value.encode_utf16());
        input.map.extend(0..=text.units() as u32);
        let syntax = Syntax::new(options.block, &options.styles.settings["codeStyle"], style.text.color);
        let mut face = style.clone();
        let mut shrunk = None;
        loop {
            let mut stacks = super::faces::Stacks::default();
            let faces = Faces::new(&mut self.worker, &face, &[], &mut stacks)?;
            let ctx = Context {
                label: None,
                input: &input,
                text,
                style: &face,
                length: options.block.length.utf16,
                faces: &faces,
            };
            let policy = Policy::new(self, options, &ctx, width, &syntax)?;
            if policy.scale < 1. && shrunk.is_none() {
                let mut at = 0;
                let mut byte = 0;
                let mut widest = 0_f64;
                let mut long = 0;
                for (k, raw) in text.value.split('\n').enumerate() {
                    options.cancel.check()?;
                    let row = Row::new(self, &ctx, &policy, raw, at, byte)?;
                    byte += raw.len() + 1;
                    let full = row.width + policy.badges.room(k);
                    widest = widest.max(full);
                    long += usize::from(full + policy.gutter > width + 0.01);
                    at = row.range.end + 1;
                }
                if widest + policy.gutter > width + 0.01 {
                    let scale = (width / (widest + policy.gutter)).clamp(policy.scale, 1.);
                    let scale = (scale * 1000.).floor() / 1000.;
                    face.text.size *= scale;
                    shrunk = Some((scale, long));
                    continue;
                }
            }
            let mut setter = Setter { worker: self, ctx, policy, shrunk, output: vec![] };
            let mut at = 0;
            let mut byte = 0;
            for (row, raw) in text.value.split('\n').enumerate() {
                options.cancel.check()?;
                let run = Row::new(setter.worker, &setter.ctx, &setter.policy, raw, at, byte)?;
                byte += raw.len() + 1;
                at = run.range.end + 1;
                if run.width <= (setter.policy.measure - setter.policy.badges.room(row)).max(1.) + 0.01 {
                    setter.push(row, run, false, false, None)?;
                } else {
                    setter.split(row, raw, run)?;
                }
            }
            return Ok(Paragraph {
                opening: None,
                depth: setter.output.len() as f64 * style.text.leading,
                lines: setter.output.into(),
                substituted: faces.substituted,
                emergency: false,
                runt: false,
                tightened: None,
            });
        }
    }
}
