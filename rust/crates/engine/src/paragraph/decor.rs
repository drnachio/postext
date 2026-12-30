//! Drawings that go with the letters of a line: the bands and lines of the
//! highlighter styles, underlines and strikes, and the marks set beside East
//! Asian characters. They follow the placed runs, so they never change how a
//! text is measured or divided.
use super::{GlyphRun, Line};
use crate::markup::{Attributes, Inline, Span, Text};
use crate::style::annotations::{Annotations, BOOK, DOTS, FOLD, MARK, MARK_STYLE, NAME, SIDE, SLANTED};
use crate::style::highlight::{DotShape, Dots, LineShape, MarkStyle, over};
use crate::style::links::LinkLook;
use crate::utf16::Utf16 as _;
use crate::{Color, FontFace, ParagraphStyle, PathElement, Rect, TextLength};
use std::ops::Range;
use std::sync::{Arc, OnceLock};
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

mod shapes;
use shapes::Pencil;

const CENTRAL: f64 = FontFace::DEFAULT_CENTRAL_BASELINE;
/// Distances and thicknesses in ems of the marked text.
const GAP: f64 = 0.06;
const STROKE: f64 = 0.05;
const OUTLINE: f64 = 0.035;
const LINE_AT: f64 = 0.08;
const WAVE_AT: f64 = 0.1;
const WAVE_HEIGHT: f64 = 0.08;
const WAVE_LENGTH: f64 = 0.25;
const DOUBLE_GAP: f64 = 0.08;
const DOTTED_SIZE: f64 = 0.08;
const DOTTED_PITCH: f64 = 0.16;
/// How far the dots move out when a line marks the same text on their side.
const PAST_LINE: f64 = 0.16;
const BAND: (f64, f64) = (0.8, 0.25);

/// What a drawing of a line stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LineMarkKind {
    /// Band of a highlighter, under the letters.
    Highlight,
    /// Line of a highlighter style.
    HighlightLine,
    /// Underline of the text.
    Underline,
    /// Line through the text.
    Strike,
    /// Emphasis mark of one character.
    Emphasis,
    /// Line beside a name, a title or a passage.
    Sideline,
}

/// How a drawing is made, for the outputs that draw it on their own. Lengths
/// are those of the outline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum LineForm {
    /// One straight line.
    #[default]
    Bar,
    /// A band. `mark` tells the passages of a text apart, and `corners` are
    /// the radii of its two ends.
    Band {
        mark: u32,
        corners: [f64; 2],
        rough: f64,
    },
    /// Two lines. `gap` is between their middles.
    Double {
        gap: f64,
        thickness: f64,
    },
    /// Dots, `gap` from one middle to the next.
    Dotted {
        size: f64,
        gap: f64,
    },
    Dashed {
        thickness: f64,
    },
    Wave {
        height: f64,
        period: f64,
    },
    /// The mark of one character. `pen` is the outline of an open one.
    Dot {
        shape: DotShape,
        open: bool,
        size: f64,
        pen: f64,
    },
}

/// One drawing of a line. Coordinates are relative to the line's aligned
/// drawing origin, as those of its glyphs.
#[derive(Clone, Debug, PartialEq)]
pub struct LineMark {
    /// What it stands for.
    pub kind: LineMarkKind,
    /// Outline, or axis when it has a stroke.
    pub path: Box<[PathElement]>,
    /// Width of the pen that follows the path. None for a filled outline.
    pub stroke: Option<f64>,
    /// Resolved ink.
    pub color: Color,
    /// Extent of the drawing.
    pub bounds: Rect,
    /// An underline below a link. It gives way to the line that the link
    /// has in some outputs.
    pub linked: bool,
    pub(crate) form: LineForm,
}

/// Line under the words of a link, with the spaces between them. Coordinates
/// are relative to the line's aligned drawing origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkUnderline {
    /// Where the first word starts.
    pub start: f64,
    /// Distance to the end of the last word.
    pub length: f64,
    /// Middle of the line.
    pub y: f64,
    /// Full thickness.
    pub thickness: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Drawings {
    /// Under the letters.
    pub bands: Vec<LineMark>,
    /// Over the letters.
    pub marks: Vec<LineMark>,
}

/// The drawings of a line, made when they are first asked for. A copy of the
/// line starts without them, since it can change before it is drawn.
#[derive(Debug, Default)]
pub(crate) struct Drawn(OnceLock<Box<Drawings>>);
impl Clone for Drawn {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for Drawn {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, PartialEq)]
struct Highlight {
    id: u32,
    style: Arc<MarkStyle>,
    range: Range<usize>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct DotLook {
    pub shape: DotShape,
    pub open: bool,
    pub over: bool,
    /// Only on East Asian characters.
    pub eastern: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Side {
    pub id: u32,
    pub shape: LineShape,
    pub over: bool,
}

/// The drawings that a run of formatted text asks for.
#[derive(Debug, PartialEq)]
pub(crate) struct Decor {
    highlight: Option<Highlight>,
    pub dots: Option<DotLook>,
    pub side: Option<Side>,
    pub name: Option<u32>,
    pub title: Option<u32>,
    ink: Option<Color>,
}

impl Decor {
    /// Ink of the highlighted text.
    pub fn color(&self) -> Option<Color> {
        self.highlight.as_ref()?.style.color
    }
}

fn number(attrs: &Attributes, key: &str) -> Option<u32> {
    attrs.get(key)?.parse().ok()
}

/// Whether the emphasis of a run is set with dots on its East Asian
/// characters.
///
/// The italics that a style gives a caption are not emphasis: they slant.
pub(crate) fn dotted(style: &ParagraphStyle, span: &Span) -> bool {
    span.marks.italic
        && !span.attrs.contains_key(SLANTED)
        && style.annotations.as_ref().is_some_and(|a| a.dotted)
        && matches!(span.role, Inline::Text | Inline::Link(_) | Inline::Mark(_) | Inline::Code)
}

/// Shape of the marks of a passage, whether they are open and whether they
/// stand over the line. `own` is what the passage asks for.
pub(crate) fn emphasis_mark(rules: &Annotations, vertical: bool, own: &str) -> (DotShape, bool, bool) {
    let mut parts = own.split('/').map(Some);
    let mut next = || parts.next().flatten();
    let look = Dots::named(next(), next(), next()).or(rules.marks.dots);
    let shape = look.shape.unwrap_or(DotShape::Dot);
    (shape, look.open.unwrap_or(shape == DotShape::Circle), look.over.unwrap_or(vertical))
}

/// Characters that take dots instead of slanting.
pub(crate) fn eastern(c: char) -> bool {
    use unicode_script::{Script, UnicodeScript};
    matches!(c, '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}' | 'ー')
        || matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Bopomofo)
}

/// Highlights of character styles count from here, past those of the source.
pub(crate) const STYLED: u32 = 1_000_000;

/// The highlighter style that the character style of a run names. A mark in
/// the source goes first, and a name that nothing defines marks nothing.
pub(crate) fn marked_by_style<'a>(style: &'a ParagraphStyle, span: &Span) -> Option<&'a Arc<MarkStyle>> {
    if span.marks.character.is_none() || span.attrs.contains_key(MARK) {
        return None;
    }
    style.annotations.as_deref()?.marks.named(style.character(span)?.mark.as_deref()?)
}

/// What each run of a text asks for. Empty when none asks for anything.
pub(super) fn read(text: &Text, style: &ParagraphStyle) -> Vec<Option<Arc<Decor>>> {
    let Some(rules) = style.annotations.as_deref() else { return vec![] };
    let marked = |s: &Span| {
        let a = &s.attrs;
        dotted(style, s)
            || marked_by_style(style, s).is_some()
            || !a.is_empty()
                && ([MARK, DOTS, SIDE, NAME].iter().any(|&k| a.contains_key(k)) || rules.lined && a.contains_key(BOOK))
    };
    if !text.spans.iter().any(marked) {
        return vec![];
    }
    let vertical = style.writing.vertical();
    let spans = &text.spans;
    let mut out: Vec<Option<Arc<Decor>>> = Vec::with_capacity(spans.len());
    let mut open: Option<(u32, Range<usize>)> = None;
    for (i, span) in spans.iter().enumerate() {
        let attrs = &span.attrs;
        if !marked(span) {
            out.push(None);
            continue;
        }
        // Equal neighbours share their description.
        if i > 0
            && spans[i - 1].attrs == *attrs
            && spans[i - 1].marks.italic == span.marks.italic
            && spans[i - 1].marks.character == span.marks.character
            && out[i - 1].is_some()
        {
            let same = out[i - 1].clone();
            out.push(same);
            continue;
        }
        let highlight = number(attrs, MARK).and_then(|id| {
            if open.as_ref().is_none_or(|o| o.0 != id) {
                let own = |s: &&Span| number(&s.attrs, MARK) == Some(id);
                let last = spans[i..].iter().take_while(own).last().unwrap_or(span);
                open = Some((id, span.range.start..last.range.end));
            }
            let look = rules.marks.style(attrs.get(MARK_STYLE).map_or("", |s| s.trim()))?;
            Some(Highlight { id, style: look.clone(), range: open.as_ref()?.1.clone() })
        });
        let highlight = highlight.or_else(|| {
            let look = marked_by_style(style, span)?;
            let same = |s: &&Span| s.marks.character == span.marks.character && !s.attrs.contains_key(MARK);
            let first = i - spans[..i].iter().rev().take_while(same).count();
            let last = spans[i..].iter().take_while(same).last().unwrap_or(span);
            let range = spans[first].range.start..last.range.end;
            Some(Highlight { id: STYLED + first as u32, style: look.clone(), range })
        });
        // A folded note is set in rows of its own, where nothing else fits.
        let beside = !attrs.contains_key(FOLD);
        let own = attrs.get(DOTS);
        let dots = (beside && (own.is_some() || dotted(style, span))).then(|| {
            let (shape, open, over) = emphasis_mark(rules, vertical, own.map_or("", String::as_str));
            DotLook { shape, open, over, eastern: own.is_none() }
        });
        let side = attrs.get(SIDE).filter(|_| beside).and_then(|v| {
            let mut parts = v.split('/');
            let id = parts.next()?.parse().ok()?;
            let shape = LineShape::named(parts.next()).filter(|s| *s != LineShape::Dashed);
            let over = over(parts.next()).unwrap_or(vertical);
            Some(Side { id, shape: shape.unwrap_or(LineShape::Solid), over })
        });
        out.push(Some(Arc::new(Decor {
            highlight,
            dots,
            side,
            name: number(attrs, NAME).filter(|_| beside),
            title: attrs
                .get(BOOK)
                .filter(|_| beside && rules.lined)
                .and_then(|ids| ids.rsplit('/').next()?.parse().ok()),
            ink: rules.marks.ink,
        })));
    }
    out
}

/// What a placed run needs to be decorated.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RunDecor {
    pub look: Option<Arc<Decor>>,
    /// Interval of the paragraph's text.
    pub plain: Range<usize>,
    /// Middle and thickness of the underline and the strike of the face.
    pub lines: [Option<(f64, f64)>; 2],
    /// Movement of the letters across the line, positive downwards.
    pub shift: f64,
    /// Tracking after the last letter.
    pub trail: f64,
    /// Advance of the hyphen that divides the word at the end.
    pub hyphen: f64,
    /// Middle of the characters over the baseline, in ems.
    pub central: f64,
    /// The links can have a line of their own.
    pub links: bool,
}

/// Where a run stands, for its drawings.
pub(super) struct Seat {
    pub plain: Range<usize>,
    /// Main face of the text, which can lack some of its characters.
    pub font: crate::FontId,
    pub span: Option<usize>,
    pub shift: f64,
    pub trail: f64,
    pub hyphen: f64,
    pub ruled: bool,
}

impl Seat {
    pub fn decor(self, fonts: &crate::FontLibrary, ctx: &super::ink::Context<'_>) -> Option<Arc<RunDecor>> {
        let look = self.span.and_then(|i| ctx.input.look(i)).cloned();
        if look.is_none() && !self.ruled {
            return None;
        }
        Some(Arc::new(RunDecor {
            look,
            plain: self.plain,
            lines: fonts.get(self.font).map_or([None; 2], FontFace::rules),
            shift: self.shift,
            trail: self.trail,
            hyphen: self.hyphen,
            central: ctx.faces.central_em,
            links: ctx.style.annotations.as_ref().is_some_and(|a| a.marks.links),
        }))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    Under,
    Through,
}

/// Neighbouring runs of one passage, from left to right.
struct Passage {
    runs: Vec<usize>,
    id: u32,
}

struct Artist<'a> {
    line: &'a Line,
    vertical: bool,
    /// Pen across the line at the alphabetic baseline.
    base: f64,
}

impl<'a> Artist<'a> {
    fn new(line: &'a Line) -> Self {
        let vertical = line.writing.vertical();
        let base = line.baseline - if vertical { line.alphabetic_offset } else { 0. };
        Self { line, vertical, base }
    }
    fn pencil(&self) -> Pencil {
        Pencil::new(self.vertical, self.base)
    }
    fn look(&self, i: usize) -> Option<&'a Decor> {
        self.line.runs[i].decor.as_ref()?.look.as_deref()
    }

    /// The passages that `id` tells apart. A space, and what the layout adds
    /// when `added` is set, goes on with the passage on both its sides.
    fn passages(&self, added: bool, id: impl Fn(&GlyphRun) -> Option<u32>) -> Vec<Passage> {
        let mut out: Vec<Passage> = vec![];
        let mut open = false;
        for (i, run) in self.line.runs.iter().enumerate() {
            if run.space || added && run.span.is_none() && !run.leader {
                continue;
            }
            let own = id(run);
            match out.last_mut() {
                Some(last) if open && own == Some(last.id) => last.runs.push(i),
                _ => {
                    open = own.is_some();
                    out.extend(own.map(|id| Passage { runs: vec![i], id }));
                }
            }
        }
        out
    }

    fn central(&self, run: &GlyphRun) -> f64 {
        if self.vertical { run.decor.as_ref().map_or(CENTRAL, |d| d.central) } else { CENTRAL }
    }
    fn shift(&self, run: &GlyphRun) -> f64 {
        if self.vertical && run.rotation == 0 { 0. } else { run.decor.as_ref().map_or(0., |d| d.shift) }
    }
    fn text(&self, run: &GlyphRun) -> &'a str {
        self.line.text.get(run.text.clone()).unwrap_or("")
    }

    /// Middle of the line of a run and its thickness.
    fn rule(&self, run: &GlyphRun, rule: Rule) -> (f64, f64) {
        let em = run.size;
        let shift = self.shift(run);
        let central = self.vertical || self.text(run).chars().any(cjk);
        let middle = self.central(run);
        if central && rule == Rule::Under {
            // Beside the characters, as a side line in its usual place.
            let out = if self.vertical { -1. } else { 1. };
            return (((0.5 + LINE_AT) * out - middle) * em + shift, (STROKE * em).max(0.5));
        }
        let own = run.decor.as_ref().and_then(|d| d.lines[usize::from(rule == Rule::Through)]);
        let (at, thickness) = own.unwrap_or(if rule == Rule::Under { (-0.12, STROKE) } else { (0.28, STROKE) });
        let at = if central { middle } else { at };
        (shift - at * em, (thickness * em).max(0.5))
    }

    fn highlights(&self, out: &mut Drawings) {
        let highlight = |i: usize| self.look(i)?.highlight.as_ref();
        let of = |r: &GlyphRun| Some(r.decor.as_ref()?.look.as_ref()?.highlight.as_ref()?.id);
        for passage in self.passages(false, of) {
            let runs = &self.line.runs;
            let key = |i: &usize| runs[*i].text.start;
            let (Some(&first), Some(&last)) =
                (passage.runs.iter().min_by_key(|i| key(i)), passage.runs.iter().max_by_key(|i| key(i)))
            else {
                continue;
            };
            let Some(Highlight { id, style, range }) = highlight(first) else { continue };
            let plain = |i: usize| runs[i].decor.as_ref().map_or(0..0, |d| d.plain.clone());
            // One run can hold both ends of the phrase, or only one of them.
            let ends = |i: usize, left: bool| {
                let leads = first != last || left != runs[i].rtl();
                let closes = first != last || left == runs[i].rtl();
                style.whole
                    || i == first && leads && plain(i).start <= range.start
                    || i == last && closes && plain(i).end >= range.end
            };
            let (from, to) = (passage.runs[0], passage.runs[passage.runs.len() - 1]);
            let left = runs[from].start;
            let right = runs[to].start + runs[to].advance - runs[to].decor.as_ref().map_or(0., |d| d.hyphen);
            let em = passage.runs.iter().map(|&i| runs[i].size).fold(0., f64::max);
            if right <= left {
                continue;
            }
            if let Some(color) = style.background {
                let beside = style.beside.pixels(em);
                let (start, end) = (ends(from, true), ends(to, false));
                // A part of a word with one end of the phrase is closed at both.
                let word = !self.line.text[runs[first].text.start..runs[last].text.end].contains(char::is_whitespace);
                let (start, end) = if word { (start || end, start || end) } else { (start, end) };
                let left = left - if start { beside } else { 0. };
                let right = right + if end { beside } else { 0. };
                let top = -(BAND.0 * em + style.above.pixels(em));
                let height = (BAND.0 + BAND.1) * em + style.above.pixels(em) + style.below.pixels(em);
                if height > 0. {
                    let radius = style.radius.pixels(em).min(height / 2.);
                    let corner = |ends| if ends { radius } else { 0. };
                    let mut pencil = self.pencil();
                    pencil.band(
                        Rect::new(left, top, right - left, height),
                        [corner(start), corner(end)],
                        style.rough,
                        // The same edges in every drawing of the page.
                        id.wrapping_mul(7919).wrapping_add(left.round().max(0.) as u32),
                    );
                    pencil.form =
                        LineForm::Band { mark: *id, corners: [corner(start), corner(end)], rough: style.rough };
                    out.bands.push(pencil.fill(LineMarkKind::Highlight, color));
                }
            }
            let Some(line) = &style.line else { continue };
            let run = &runs[first];
            let (y, own) = self.rule(run, if line.through { Rule::Through } else { Rule::Under });
            let thickness = line.thickness.map_or(own, |t: TextLength| t.pixels(em).max(0.5));
            let away = if line.through {
                0.
            } else if self.vertical {
                -1.
            } else {
                1.
            };
            let color = line.color.unwrap_or(run.color);
            let stroke = Stroke { from: left, length: right - left, y, em, thickness, away };
            out.marks.push(stroke.draw(self.pencil(), line.shape, LineMarkKind::HighlightLine, color));
        }
    }

    /// The lines of underlined or struck text. Each face has its own, and
    /// the parts of a passage meet.
    fn rules(&self, rule: Rule, out: &mut Vec<LineMark>) {
        struct Part {
            from: f64,
            to: f64,
            y: f64,
            thickness: f64,
            color: Color,
            linked: bool,
        }
        let has = |r: &GlyphRun| if rule == Rule::Under { r.underline } else { r.strike };
        let mut parts: Vec<Part> = vec![];
        let mut open = false;
        let mut bridged = false;
        for run in self.line.runs.iter() {
            if !has(run) || run.leader {
                open = false;
                continue;
            }
            if run.space {
                bridged = open;
                continue;
            }
            let trail = run.decor.as_ref().map_or(0., |d| d.trail + d.hyphen);
            let left = run.start;
            let right = left.max(left + run.advance - trail);
            let (y, thickness) = self.rule(run, rule);
            let linked =
                run.linked && !self.vertical && rule == Rule::Under && run.decor.as_ref().is_some_and(|d| d.links);
            let mut from = left;
            if open && let Some(last) = parts.last_mut() {
                let same = last.color == run.color && last.linked == linked;
                let level = (last.y - y).abs() < 1e-6 && (last.thickness - thickness).abs() < 1e-6;
                // A raised figure does not move the line.
                if same && (level || run.script_size) {
                    last.to = last.to.max(right);
                    bridged = false;
                    continue;
                }
                if bridged || (last.to - left).abs() < 0.5 {
                    // The line of a link ends with its last word.
                    if last.linked && !linked {
                        from = last.to;
                    } else {
                        last.to = last.to.max(left);
                    }
                }
            }
            parts.push(Part { from, to: right, y, thickness, color: run.color, linked });
            open = true;
            bridged = false;
        }
        let kind = if rule == Rule::Under { LineMarkKind::Underline } else { LineMarkKind::Strike };
        for p in parts.iter().filter(|p| p.to > p.from) {
            let mut pencil = self.pencil();
            pencil.bar(p.from, p.y, p.to - p.from, p.thickness);
            out.push(LineMark { linked: p.linked, ..pencil.fill(kind, p.color) });
        }
    }

    /// The words of each link, with the spaces between them.
    fn links(&self) -> Vec<LinkUnderline> {
        let runs = &self.line.runs;
        let of = |r: &GlyphRun| r.link_span.filter(|_| r.linked).map(|n| n.get());
        let rule = |p: Passage| {
            let (first, last) = (&runs[p.runs[0]], &runs[p.runs[p.runs.len() - 1]]);
            let em = p.runs.iter().map(|&i| runs[i].size).fold(0., f64::max);
            let (from, to) = (first.start, last.start + last.advance);
            let y = self.base + LinkLook::UNDER * em;
            (to > from).then(|| LinkUnderline {
                start: from,
                length: to - from,
                y,
                thickness: (LinkLook::STROKE * em).max(0.5),
            })
        };
        self.passages(false, of).into_iter().filter_map(rule).collect()
    }

    /// Lines and dots beside the characters.
    fn beside(&self, out: &mut Vec<LineMark>) {
        let runs = &self.line.runs;
        if !(0..runs.len())
            .filter_map(|i| self.look(i))
            .any(|d| d.dots.is_some() || d.side.is_some() || d.name.is_some() || d.title.is_some())
        {
            return;
        }
        let ink = |d: &Decor| d.ink.unwrap_or(self.line.base_color);
        let mut lined = vec![[false; 2]; runs.len()];
        // Passage, drawing, side of the text and whether an author asked for it.
        type Read = fn(&Decor) -> Option<(u32, LineShape, bool, bool)>;
        let kinds: [Read; 3] = [
            |d| Some((d.name?, LineShape::Solid, false, false)),
            |d| Some((d.title?, LineShape::Wavy, false, false)),
            |d| d.side.as_ref().map(|s| (s.id, s.shape, s.over, true)),
        ];
        for (k, kind) in kinds.into_iter().enumerate() {
            let list = self.passages(k == 2, |r| Some(kind(r.decor.as_ref()?.look.as_ref()?)?.0));
            let looks: Vec<_> = list.iter().filter_map(|p| kind(self.look(p.runs[0])?)).collect();
            for (n, (passage, &(_, shape, over, _))) in list.iter().zip(&looks).enumerate() {
                let first = &runs[passage.runs[0]];
                let em = first.size;
                let mut from = first.start;
                let mut to = f64::MIN;
                for &i in &passage.runs {
                    let trail = runs[i].decor.as_ref().map_or(0., |d| d.trail);
                    to = to.max(runs[i].start + runs[i].advance - trail);
                    lined[i][usize::from(over)] = true;
                }
                // Two lines that meet leave a gap between them.
                let meets = |a: usize, b: usize| {
                    let (Some(one), Some(two)) = (list.get(a), list.get(b)) else { return false };
                    looks[a].2 == looks[b].2 && one.runs[one.runs.len() - 1] + 1 == two.runs[0]
                };
                if n > 0 && meets(n - 1, n) {
                    from += em / 8.;
                }
                if meets(n, n + 1) {
                    to -= em / 8.;
                }
                if to <= from {
                    continue;
                }
                let away = if over { -1. } else { 1. };
                let edge = (away * 0.5 - self.central(first)) * em + self.shift(first);
                let (at, thickness) = match shape {
                    LineShape::Wavy => (WAVE_AT * em, (STROKE * em * 0.9).max(0.5)),
                    LineShape::Double => (LINE_AT * em, (OUTLINE * em).max(0.4)),
                    _ => (LINE_AT * em, (STROKE * em).max(0.5)),
                };
                let color = self.look(passage.runs[0]).map_or(self.line.base_color, ink);
                let length = to - from;
                let mut pencil = self.pencil();
                let y = edge + away * at;
                let kind = LineMarkKind::Sideline;
                out.push(match shape {
                    LineShape::Wavy => {
                        pencil.wave(from, y, length, WAVE_HEIGHT * em, WAVE_LENGTH * em);
                        pencil.stroke(kind, color, thickness)
                    }
                    LineShape::Double => {
                        let gap = DOUBLE_GAP * em;
                        pencil.double(from, y + away * gap / 2., length, gap, thickness);
                        pencil.fill(kind, color)
                    }
                    LineShape::Dotted => {
                        pencil.dotted(from, y, length, DOTTED_SIZE * em, DOTTED_PITCH * em);
                        pencil.fill(kind, color)
                    }
                    LineShape::Solid | LineShape::Dashed => {
                        pencil.bar(from, y, length, thickness);
                        pencil.fill(kind, color)
                    }
                });
            }
        }
        for (i, run) in runs.iter().enumerate() {
            if run.space {
                continue;
            }
            if let Some(look) = self.look(i)
                && let Some(dots) = &look.dots
            {
                self.dots(run, dots, lined[i][usize::from(dots.over)], ink(look), out);
            }
        }
    }

    /// Extent of a reading across the line, on one of its sides.
    fn reading(&self, run: &GlyphRun, over: bool) -> Option<Range<f64>> {
        let reading = self.line.readings().get(self.line.reading_index(run)?)?;
        let side = if over { crate::RubyPosition::Over } else { crate::RubyPosition::Under };
        if reading.position != side {
            return None;
        }
        reading.runs.iter().fold(None, |sum: Option<Range<f64>>, part| {
            let em = part.line.runs.iter().map(|r| r.size).fold(0., f64::max);
            let middle = part.dy - CENTRAL * em;
            let (a, b) = (middle - em / 2., middle + em / 2.);
            Some(sum.map_or(a..b, |s| s.start.min(a)..s.end.max(b)))
        })
    }

    fn dots(&self, run: &GlyphRun, look: &DotLook, lined: bool, color: Color, out: &mut Vec<LineMark>) {
        let em = run.size;
        let size = em
            * match look.shape {
                DotShape::Dot => 0.16,
                DotShape::Circle => 0.2,
                DotShape::Sesame => 0.3,
            };
        let axis = self.shift(run) - self.central(run) * em;
        let away = if look.over { -1. } else { 1. };
        let past = if lined { PAST_LINE * em } else { 0. };
        let mut y = axis + away * (em / 2. + GAP * em + past + size / 2.);
        if let Some(reading) = self.reading(run, look.over) {
            // Outside the reading that shares the side.
            y = if look.over {
                y.min(reading.start - GAP * em - size / 2.)
            } else {
                y.max(reading.end + GAP * em + size / 2.)
            };
        }
        let trail = run.decor.as_ref().map_or(0., |d| d.trail);
        let pen = (OUTLINE * em).max(0.4);
        let mut put = |at: f64| {
            let mut pencil = self.pencil();
            match look.shape {
                DotShape::Sesame => pencil.sesame(at, y, size),
                _ if look.open => pencil.circle(at, y, (size / 2. - pen / 2.).max(0.)),
                _ => pencil.circle(at, y, size / 2.),
            }
            pencil.fits(Rect::new(at - size / 2., y - size / 2., size, size));
            pencil.form = LineForm::Dot { shape: look.shape, open: look.open, size, pen };
            let mark = if look.open {
                pencil.stroke(LineMarkKind::Emphasis, color, pen)
            } else {
                pencil.fill(LineMarkKind::Emphasis, color)
            };
            out.push(mark);
        };
        let text = self.text(run);
        // Digits that share a square take one dot, which an emphasis of East
        // Asian characters does not give them.
        let marked = |c: char| !unmarked(c) && (!look.eastern || eastern(c));
        if run.combined {
            if text.chars().next().is_some_and(marked) {
                put(run.start + (run.advance - trail) / 2.);
            }
            return;
        }
        let glyphs = &self.line.glyphs[run.glyphs.clone()];
        let mut unit = glyphs.iter().map(|g| g.cluster).min().unwrap_or(0);
        for g in text.graphemes(true) {
            let at = unit;
            unit += g.utf16_len() as u32;
            if !g.chars().next().is_some_and(marked) {
                continue;
            }
            // Letters joined in one glyph share its width.
            let own = |v: &&crate::Glyph| v.cluster <= at && at < v.cluster_end;
            let Some(first) = glyphs.iter().find(own) else { continue };
            let start = glyphs.iter().filter(own).map(|v| v.pen).fold(f64::MAX, f64::min);
            let width: f64 = glyphs.iter().filter(own).map(|v| v.advance).sum();
            let part = f64::from(unit - at) / f64::from(first.cluster_end - first.cluster).max(1.);
            let before = f64::from(at - first.cluster) / f64::from(first.cluster_end - first.cluster).max(1.);
            put(start + width * before + (width * part - trail) / 2.);
        }
    }
}

/// Characters set on the grid of East Asian text.
fn cjk(c: char) -> bool {
    postext_measure::cjk::classes::is_cjk_code_point(c as u32, true)
}

/// Punctuation, spaces and controls have no emphasis mark.
fn unmarked(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Separator)
        || matches!(c.general_category(), GeneralCategory::Control | GeneralCategory::Format)
}

/// The line of a highlighter style along one part of its passage.
struct Stroke {
    from: f64,
    length: f64,
    y: f64,
    em: f64,
    thickness: f64,
    /// Direction away from the letters.
    away: f64,
}

impl Stroke {
    fn draw(&self, mut pencil: Pencil, shape: LineShape, kind: LineMarkKind, color: Color) -> LineMark {
        let &Self { from, length, y, em, thickness, away } = self;
        match shape {
            LineShape::Solid => pencil.bar(from, y, length, thickness),
            LineShape::Double => {
                let gap = (DOUBLE_GAP * em).max(thickness * 2.);
                pencil.double(from, y + away * gap / 2., length, gap, thickness);
            }
            LineShape::Dotted => {
                let size = (DOTTED_SIZE * em).max(thickness);
                pencil.dotted(from, y, length, size, (DOTTED_PITCH * em).max(size * 2.));
            }
            LineShape::Dashed => pencil.dashed(from, y, length, thickness),
            LineShape::Wavy => {
                let height = (WAVE_HEIGHT * em).max(thickness * 2.);
                pencil.wave(from, y + away * height / 2., length, height, WAVE_LENGTH * em);
                return pencil.stroke(kind, color, thickness);
            }
        }
        pencil.fill(kind, color)
    }
}

impl Line {
    /// Where the links have their line in the outputs that give them one.
    /// Vertical text has none. [crate::Snapshot::paint_for] draws them.
    pub fn link_underlines(&self) -> Vec<LinkUnderline> {
        if self.writing.vertical() || !self.runs.iter().any(|r| r.linked) {
            return vec![];
        }
        Artist::new(self).links()
    }
    fn drawings(&self) -> &Drawings {
        static NONE: Drawings = Drawings { bands: vec![], marks: vec![] };
        if !self.runs.iter().any(|r| r.decor.is_some()) {
            return &NONE;
        }
        self.drawn.0.get_or_init(|| {
            let artist = Artist::new(self);
            let mut out = Drawings::default();
            artist.beside(&mut out.marks);
            artist.rules(Rule::Through, &mut out.marks);
            artist.rules(Rule::Under, &mut out.marks);
            artist.highlights(&mut out);
            Box::new(out)
        })
    }
    /// Bands of the highlighter styles, to be painted before the letters.
    /// Translate them by [crate::PlacedLine::origin], then apply the
    /// transform of the fragment.
    pub fn highlights(&self) -> &[LineMark] {
        &self.drawings().bands
    }
    /// The sides where the text asks for dots and lines beside its East Asian
    /// characters: over it, and under it.
    pub(crate) fn mark_sides(&self) -> [bool; 2] {
        let mut out = [false; 2];
        for run in self.runs.iter() {
            let Some(look) = run.decor.as_ref().and_then(|d| d.look.as_ref()) else { continue };
            let text = self.text.get(run.text.clone()).unwrap_or_default();
            let dots = look.dots.as_ref().filter(|d| !d.eastern || text.chars().any(eastern));
            for over in dots.map(|d| d.over).into_iter().chain(look.side.as_ref().map(|s| s.over)) {
                out[usize::from(!over)] = true;
            }
            out[1] |= look.name.is_some() || look.title.is_some();
        }
        out
    }
    /// Underlines, strikes and the marks beside the characters, to be
    /// painted over the letters.
    pub fn marks(&self) -> &[LineMark] {
        &self.drawings().marks
    }
}
