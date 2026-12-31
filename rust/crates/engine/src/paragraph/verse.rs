//! Verse line by line. Every written line is measured on its own, then
//! placed against the longest line of the whole poem. The two halves of
//! a classical bayt are brought to one width and share a line.
use super::{Composer, Context, Glyph, GlyphRun, Line, Measures, Paragraph, Setting, ink::Piece};
use crate::utf16::Utf16 as _;
use crate::{
    Error, ParagraphStyle, Point, Result, Typesetter,
    markup::{Fragment, Text},
};
use std::sync::Arc;

/// Wide enough for any written line.
const ONE_LINE: f64 = 1e7;
/// How much further verse elongates a join than prose.
const KASHIDA_SCALE: f64 = 2.;
const EPSILON: f64 = 0.01;

/// Where a line that is too wide continues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turnover {
    Hang,
    Right,
}

/// Settings of a poem set line by line, in document pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineSettings {
    pub indent_step: f64,
    pub turnover: Turnover,
    pub hang: f64,
    pub mark: Arc<str>,
    pub centred: bool,
    pub tighten: bool,
}

/// Settings of a poem set in pairs of hemistichs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BaytSettings {
    pub gap: f64,
    pub width: Option<f64>,
    pub centred: bool,
    pub ornament: Option<Arc<str>>,
    pub kashida: Option<(u32, u32, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum VerseSettings {
    Lines(LineSettings),
    Bayts(BaytSettings),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Written {
    /// Leading spaces.
    pub indent: f64,
    /// Starts where the line above ended.
    pub stepped: bool,
}

/// One paragraph of the poem.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stanza {
    pub text: Text,
    /// UTF-16 length of its source.
    pub length: usize,
    pub rows: Vec<Written>,
}

/// A line brought to a given width, for the one line it applies to.
pub(super) struct Fill {
    target: f64,
    floor: f64,
    kashida: Option<(u32, u32, f64)>,
    rich: postext_measure::RichParagraphMeasurer,
}

impl Fill {
    pub(super) fn apply(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, pieces: &[Piece]) -> Vec<Piece> {
        use postext_measure::rich::kashida::{LineOptions, LinePiece};
        let mut pieces = pieces.to_vec();
        let width = |pieces: &[Piece]| pieces.iter().map(|p| p.width).sum::<f64>();
        let excess = width(&pieces) - self.target;
        if excess > 0. {
            let give = |p: &Piece| if p.space { p.width * (1. - self.floor) } else { 0. };
            let room = pieces.iter().map(give).sum::<f64>();
            let share = if room > 0. { (excess / room).min(1.) } else { 0. };
            for p in &mut pieces {
                p.width -= give(p) * share;
            }
            return pieces;
        }
        if let Some((preset, per_word, max_length)) = self.kashida {
            let options = LineOptions {
                fonts: &ctx.faces.specs,
                has_language: !ctx.style.text.shaping_language().is_empty(),
                measure: self.target,
                // Verse stretches its joins before any space.
                space: 0.,
                preset,
                per_word,
                max_length: max_length * KASHIDA_SCALE,
            };
            let input = pieces.iter().map(|p| LinePiece {
                units: if ctx.input.is_rigid(p.units.start) { p.units.end..p.units.end } else { p.units.clone() },
                font: p.slot,
                width: p.width,
                space: p.space,
                hyphen: p.hyphen,
            });
            if let Some(changes) =
                self.rich.justify_line(&mut worker.registry, &mut worker.words, &ctx.input.units, input, options)
            {
                for (piece, (width, additions)) in pieces.iter_mut().zip(changes.pieces()) {
                    if !additions.is_empty() {
                        piece.kashida.extend_from_slice(additions);
                        piece.width = width;
                    }
                }
            }
        }
        let short = self.target - width(&pieces);
        let spaces = pieces.iter().filter(|p| p.space).count();
        if short > 0. && spaces > 0 {
            for p in pieces.iter_mut().filter(|p| p.space) {
                p.width += short / spaces as f64;
            }
        }
        pieces
    }
}

/// How far a line can come in by its word spaces.
fn shrinkable(line: &Line, floor: f64) -> f64 {
    line.runs.iter().filter(|r| r.space).map(|r| r.advance * (1. - floor)).sum()
}

/// Separately shaped lines set side by side as one.
pub(super) struct Assembly {
    text: String,
    units: u32,
    runs: Vec<GlyphRun>,
    glyphs: Vec<Glyph>,
    edges: Vec<(u32, f64)>,
    kashida: Vec<u32>,
    baseline: f64,
}
impl Assembly {
    pub(super) fn new(baseline: f64) -> Self {
        Self { text: String::new(), units: 0, runs: vec![], glyphs: vec![], edges: vec![], kashida: vec![], baseline }
    }
    pub(super) fn append(&mut self, line: &Line, start: f64, decoration: bool) {
        let dy = self.baseline - line.baseline;
        let delta = if line.writing.vertical() { Point::new(dy, start) } else { Point::new(start, dy) };
        let (base, bytes, units) = (self.glyphs.len(), self.text.len(), self.units);
        for g in line.glyphs.iter() {
            let mut glyph = *g;
            glyph.origin = glyph.origin + delta;
            glyph.pen += start;
            if decoration {
                (glyph.cluster, glyph.cluster_end) = (units, units);
            } else {
                glyph.cluster += units;
                glyph.cluster_end += units;
            }
            self.glyphs.push(glyph);
        }
        for r in line.runs.iter() {
            let mut run = r.clone();
            run.glyphs = base + r.glyphs.start..base + r.glyphs.end;
            run.ink = r.ink.map(|b| b.translate(delta));
            run.start += start;
            if decoration {
                (run.span, run.link_span, run.linked, run.leader) = (None, None, false, true);
                run.text = bytes..bytes;
            } else {
                run.text = bytes + r.text.start..bytes + r.text.end;
            }
            self.runs.push(run);
        }
        if !decoration {
            self.edges.extend(line.letter_edges.iter().map(|(i, x)| (i + units, x + start)));
            self.kashida.extend(line.kashida.iter().flat_map(|k| k.iter()).map(|k| k + units));
            self.text.push_str(&line.text);
            self.units += line.text.utf16_len() as u32;
        }
    }
    /// White space of a set width, in the look of a run beside it.
    pub(super) fn gap(&mut self, text: &str, start: f64, advance: f64, beside: Option<&GlyphRun>, rtl: bool) {
        let from = self.text.len();
        self.text.push_str(text);
        self.units += text.utf16_len() as u32;
        let Some(beside) = beside else { return };
        self.runs.push(GlyphRun {
            chip: None,
            equation: None,
            glyphs: self.glyphs.len()..self.glyphs.len(),
            text: from..self.text.len(),
            space: true,
            underline: false,
            strike: false,
            overline: false,
            decor: None,
            span: None,
            link_span: None,
            linked: false,
            continuation: false,
            ink: None,
            level: u8::from(rtl),
            start,
            advance,
            ..beside.clone()
        });
    }
    /// Give the assembled content to `line`, whose own runs it replaces.
    pub(super) fn finish(mut self, line: &mut Line, advance: f64) {
        let start = |r: &GlyphRun| r.start;
        self.runs.sort_by(|a, b| start(a).total_cmp(&start(b)));
        self.edges.sort_unstable_by_key(|e| e.0);
        line.text = self.text.into();
        line.runs = self.runs.into();
        line.glyphs = self.glyphs.into();
        line.letter_edges = self.edges.into();
        line.kashida = (!self.kashida.is_empty()).then(|| self.kashida.into());
        line.advance = advance;
        line.natural = advance;
    }
}

impl Line {
    /// Labels of one mark in reading order, each after a gap, on the
    /// baseline of the line at `main`.
    pub(crate) fn assembled(parts: &[(Arc<Line>, f64)], main: usize) -> Arc<Line> {
        let mut line = (*parts[main].0).clone();
        let mut all = Assembly::new(line.baseline);
        let advance = parts.iter().map(|(l, gap)| l.natural + gap).sum::<f64>();
        let mut at = 0.;
        for (part, gap) in parts {
            at += gap;
            all.append(part, if line.rtl { advance - at - part.natural } else { at }, false);
            at += part.natural;
        }
        line.plain = 0..all.units as usize;
        all.finish(&mut line, advance);
        Arc::new(line)
    }
}

/// The measure of the poem and the side it starts from.
pub(super) struct Frame {
    pub measure: f64,
    /// Physical distance from the frame to the measure.
    inset: f64,
    pub rtl: bool,
}
impl Frame {
    pub(super) fn new(style: &ParagraphStyle, width: f64) -> Self {
        let end = style.end_inset.unwrap_or(style.inset);
        let rtl = style.rtl && !style.writing.vertical();
        Self { measure: (width - style.inset - end).max(EPSILON), inset: if rtl { end } else { style.inset }, rtl }
    }
    /// Put a line `start` pixels from the start side of the measure.
    pub(super) fn place(&self, line: &mut Line, start: f64) {
        let x = if self.rtl { self.measure - start - line.advance } else { start };
        line.offset = self.inset + x;
        line.alignment = 0.;
        // Its box holds the text alone, whichever way the frame reads.
        line.measure = if self.rtl { line.advance } else { self.measure };
        line.overfull = line.advance > self.measure + 0.5;
        line.last = false;
    }
}

struct Poem<'a> {
    worker: &'a mut Composer,
    style: ParagraphStyle,
    frame: Frame,
}

impl Poem<'_> {
    /// Set one cut of a stanza, addressed in the whole of it.
    fn set(
        &mut self,
        stanza: &Stanza,
        part: &Fragment,
        measures: &Measures<'_>,
        fill: Option<Fill>,
    ) -> Result<Paragraph> {
        self.worker.ink.fill = fill;
        let result = self.worker.cut((&stanza.text, stanza.length), part, &self.style, measures, Setting::Verse);
        self.worker.ink.fill = None;
        result?.ok_or_else(|| Error::Layout("unconditional line of verse declined".into()))
    }
    fn natural(&mut self, stanza: &Stanza, part: &Fragment) -> Result<(Arc<Line>, bool)> {
        let p = self.set(stanza, part, &Measures::uniform(&ONE_LINE), None)?;
        if let Some(line) = p.lines.first() {
            return Ok((line.clone(), p.substituted));
        }
        // A line without text keeps its place in the stanza.
        let leading = self.style.text.leading;
        let share = if self.style.writing.vertical() { 0.5 } else { 0.8 };
        let mut line = Line::spacer(&self.style, 0., leading, leading * share);
        let at = stanza.text.original(part.start).ok_or(Error::InvalidPosition)?;
        line.source = at..at;
        line.plain = part.start..part.start;
        Ok((Arc::new(line), p.substituted))
    }
    fn filled(
        &mut self,
        stanza: &Stanza,
        part: &Fragment,
        target: f64,
        kashida: Option<(u32, u32, f64)>,
    ) -> Result<Arc<Line>> {
        let rich = postext_measure::RichParagraphMeasurer::new();
        let fill = Fill { target, floor: self.style.min_space, kashida, rich };
        let p = self.set(stanza, part, &Measures::uniform(&ONE_LINE), Some(fill))?;
        p.lines.first().cloned().ok_or_else(|| Error::Layout("empty line of verse".into()))
    }

    fn lines(&mut self, stanzas: &[Stanza], settings: &LineSettings) -> Result<Vec<Paragraph>> {
        struct Row {
            stanza: usize,
            indent: f64,
            width: f64,
            stepped: bool,
            lines: Vec<Arc<Line>>,
            rest: f64,
        }
        let measure = self.frame.measure;
        let space = self.worker.word_space(&self.style)?;
        let mark = if settings.turnover == Turnover::Right && !settings.mark.is_empty() {
            self.worker.plain(&settings.mark, &self.style, ONE_LINE)?.lines.first().cloned()
        } else {
            None
        };
        let mut rows: Vec<Row> = vec![];
        let mut substituted = vec![false; stanzas.len()];
        let mut before = 0.;
        for (at, stanza) in stanzas.iter().enumerate() {
            for (n, part) in stanza.text.fragments('\n').iter().enumerate() {
                let info = stanza.rows.get(n).copied().unwrap_or_default();
                let (mut line, missing) = self.natural(stanza, part)?;
                substituted[at] |= missing;
                let mut width = line.advance;
                // An indent past half the measure would leave a turnover
                // no room.
                let mut indent = (info.indent * settings.indent_step).min(measure / 2.);
                if info.stepped && !rows.is_empty() {
                    indent = (before + space).min(measure - width).max(0.);
                }
                let excess = indent + width - measure;
                if settings.tighten && excess > EPSILON && excess <= shrinkable(&line, self.style.min_space) + 1e-6 {
                    width = measure - indent;
                    line = self.filled(stanza, part, width, None)?;
                }
                let stepped = info.stepped && n > 0;
                if indent + width <= measure + EPSILON {
                    before = indent + width;
                    rows.push(Row { stanza: at, indent, width, stepped, lines: vec![line], rest: 0. });
                    continue;
                }
                let room = (measure - indent).max(1.);
                let rest = match settings.turnover {
                    Turnover::Hang => settings.hang,
                    Turnover::Right => mark.as_ref().map_or(0., |m| m.advance) + space,
                }
                .min(room / 2.);
                let (widths, indents) = ([self.frame_width(room)], [0., rest]);
                let measures = Measures {
                    widths: &widths,
                    indents: &indents,
                    avoid_hyphens: &[],
                    looseness: 0,
                    whole_words: false,
                };
                let lines = self.set(stanza, part, &measures, None)?.lines.to_vec();
                let last = lines.last().map_or(0., |l| l.advance);
                before = match settings.turnover {
                    _ if lines.len() < 2 => (indent + last).min(measure),
                    Turnover::Hang => indent + rest + last,
                    Turnover::Right => measure,
                };
                rows.push(Row { stanza: at, indent, width, stepped, lines, rest });
            }
        }
        let widest = rows.iter().map(|r| (r.indent + r.width).min(measure)).fold(0., f64::max);
        let start = if settings.centred { ((measure - widest) / 2.).max(0.) } else { 0. };
        let mut result: Vec<Vec<Arc<Line>>> = vec![vec![]; stanzas.len()];
        let mut last_reading = 0;
        for row in rows {
            // Each written row was shaped on its own. Number its
            // readings within the stanza, keeping the same offset for
            // paired cells even if the row turns onto another line.
            if result[row.stanza].is_empty() {
                last_reading = 0;
            }
            let offset = last_reading;
            let turned = row.lines.len() > 1;
            for (k, mut line) in row.lines.into_iter().enumerate() {
                let l = Arc::make_mut(&mut line);
                l.joined = k > 0 || row.stepped;
                if let Some(readings) = &mut l.readings {
                    for r in Arc::make_mut(readings) {
                        if r.id != 0 {
                            r.id += offset;
                            last_reading = last_reading.max(r.id);
                        }
                    }
                }
                let mut at = row.indent + if turned { 0. } else { start };
                if k > 0 {
                    at += row.rest;
                    if settings.turnover == Turnover::Right {
                        if let Some(mark) = &mark {
                            let total = mark.advance + l.advance;
                            let mut all = Assembly::new(l.baseline);
                            let (text, sign) = if self.frame.rtl { (0., l.advance) } else { (mark.advance, 0.) };
                            all.append(mark, sign, true);
                            all.append(l, text, false);
                            all.finish(l, total);
                            l.retain_leader(mark);
                        }
                        at = (measure - l.advance).max(row.indent);
                    }
                }
                self.frame.place(l, at);
                result[row.stanza].push(line);
            }
        }
        Ok(result.into_iter().zip(substituted).map(|(lines, missing)| paragraph(lines, missing)).collect())
    }

    /// The frame that leaves `room` between the insets of the style.
    fn frame_width(&self, room: f64) -> f64 {
        room + self.style.inset + self.style.end_inset.unwrap_or(self.style.inset)
    }

    fn bayts(&mut self, stanza: &Stanza, settings: &BaytSettings) -> Result<Paragraph> {
        struct Half {
            part: Fragment,
            line: Arc<Line>,
        }
        let measure = self.frame.measure;
        let mut substituted = false;
        let mut rows = vec![];
        for row in stanza.text.fragments('\n') {
            let mut halves = vec![];
            for mut part in row.text.fragments('\t') {
                if part.text.value.trim().is_empty() {
                    continue;
                }
                part.start += row.start;
                part.spans += row.spans;
                let (line, missing) = self.natural(stanza, &part)?;
                substituted |= missing;
                halves.push(Half { part, line });
            }
            if !halves.is_empty() {
                rows.push(halves);
            }
        }
        let paired = rows.iter().any(|r| r.len() == 2);
        let widest = rows.iter().filter(|r| r.len() == 2).flatten().map(|h| h.line.advance).fold(0., f64::max);
        let half = settings.width.unwrap_or(widest).min(((measure - settings.gap) / 2.).max(0.));
        let total = 2. * half + settings.gap;
        let (x0, x1) = if !paired {
            (0., measure)
        } else if settings.centred {
            let x = ((measure - total) / 2.).max(0.);
            (x, x + total)
        } else {
            (0., total)
        };
        let ornament = match &settings.ornament {
            Some(sign) => self.worker.plain(sign, &self.style, ONE_LINE)?.lines.first().cloned(),
            None => None,
        };
        let mut lines: Vec<Arc<Line>> = vec![];
        for row in rows {
            let first = lines.len();
            if let [one, two] = row.as_slice() {
                let floor = self.style.min_space;
                let fits = |h: &Half| h.line.advance - shrinkable(&h.line, floor) <= half + EPSILON;
                if fits(one) && fits(two) {
                    let a = self.filled(stanza, &one.part, half, settings.kashida)?;
                    let b = self.filled(stanza, &two.part, half, settings.kashida)?;
                    let mut line = self.pair(&a, &b, half, settings.gap, ornament.as_deref());
                    self.frame.place(&mut line, x0);
                    lines.push(Arc::new(line));
                    continue;
                }
            }
            // One hemistich to a line: a pair too wide for the poem is
            // staggered between its two sides.
            for (n, h) in row.iter().enumerate() {
                let set = if h.line.advance <= measure + EPSILON {
                    vec![h.line.clone()]
                } else {
                    let width = [self.frame_width(measure)];
                    let measures = Measures {
                        widths: &width,
                        indents: &[0.],
                        avoid_hyphens: &[],
                        looseness: 0,
                        whole_words: false,
                    };
                    self.set(stanza, &h.part, &measures, None)?.lines.to_vec()
                };
                for mut line in set {
                    let l = Arc::make_mut(&mut line);
                    let at = match (row.len(), n) {
                        (2, 0) => x0,
                        (2, _) => x1 - l.advance,
                        _ => x0 + (x1 - x0 - l.advance) / 2.,
                    };
                    l.joined = lines.len() > first;
                    self.frame.place(l, at.min(measure - l.advance).max(0.));
                    lines.push(line);
                }
            }
        }
        Ok(paragraph(lines, substituted))
    }

    /// Both halves on one line. The gap takes what they could not fill.
    fn pair(&self, one: &Line, two: &Line, half: f64, gap: f64, ornament: Option<&Line>) -> Line {
        let total = 2. * half + gap;
        // Distances from the start side of the poem.
        let x = |start: f64, width: f64| if self.frame.rtl { total - start - width } else { start };
        let mut all = Assembly::new(one.baseline);
        all.append(one, x(0., one.advance), false);
        let open = (total - one.advance - two.advance).max(0.);
        let blank = one.runs.iter().chain(two.runs.iter()).find(|r| r.space).or(one.runs.first());
        all.gap("\t", x(one.advance, open), open, blank, self.frame.rtl);
        if let Some(sign) = ornament {
            all.append(sign, x(half + ((gap - sign.advance) / 2.).max(0.), sign.advance), true);
        }
        all.append(two, x(total - two.advance, two.advance), false);
        let mut line = one.clone();
        line.source.end = two.source.end;
        line.plain.end = two.plain.end;
        line.cuts = None;
        all.finish(&mut line, total);
        if let Some(sign) = ornament {
            line.retain_leader(sign);
        }
        line
    }
}

pub(super) fn paragraph(mut lines: Vec<Arc<Line>>, substituted: bool) -> Paragraph {
    if let Some(last) = lines.last_mut() {
        Arc::make_mut(last).last = true;
    }
    Paragraph {
        opening: None,
        depth: lines.iter().map(|l| l.height).sum(),
        lines: lines.into(),
        substituted,
        emergency: false,
        runt: false,
        tightened: None,
    }
}

impl Composer {
    /// Set one cut of a longer text, addressed in the whole of it.
    pub(super) fn cut(
        &mut self,
        (whole, length): (&Text, usize),
        part: &Fragment,
        style: &ParagraphStyle,
        measures: &Measures<'_>,
        setting: Setting<'_>,
    ) -> Result<Option<Paragraph>> {
        let end = part.start + part.text.units();
        let length = if end == whole.units() { length } else { whole.original(end).unwrap_or(length) };
        let Some(mut p) = self.setting(&part.text, length, style, measures, setting)? else { return Ok(None) };
        let first = if part.start == 0 {
            0
        } else {
            whole.escape_at(part.start).or(whole.original(part.start)).ok_or(Error::InvalidPosition)?
        };
        for (n, line) in Arc::make_mut(&mut p.lines).iter_mut().enumerate() {
            let line = Arc::make_mut(line);
            if n == 0 {
                line.source.start = first;
            }
            line.rebase(part.start, part.spans)?;
        }
        Ok(Some(p))
    }

    /// Set all the paragraphs of a poem against one another.
    pub(crate) fn poem(
        &mut self,
        stanzas: &[Stanza],
        style: &ParagraphStyle,
        width: f64,
        settings: &VerseSettings,
    ) -> Result<Vec<Paragraph>> {
        // Read as formatted text: a word wider than its line is divided with a hyphen.
        let own = ParagraphStyle { rows: Some(crate::style::Rows::Free), ..style.clone() };
        let mut poem = Poem { frame: Frame::new(style, width), style: own, worker: self };
        match settings {
            VerseSettings::Lines(settings) => poem.lines(stanzas, settings),
            VerseSettings::Bayts(settings) => stanzas.iter().map(|s| poem.bayts(s, settings)).collect(),
        }
    }
}
