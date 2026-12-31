//! Vowel marks of Arabic that meet the ink of the next line.
//!
//! The marks stand in the space between the lines, which never grows for
//! them. Two lines are compared word by word, and two words that meet at every
//! pixel along them, as 1.x compares them once painted.
use crate::utf16::Utf16 as _;
use crate::{
    CancellationToken, FontId, Point, Result, Snapshot, SourceRange,
    paint::{GlyphCache, PathElement},
    paragraph::{GlyphRun, Line},
    vdt::{Fragment, PlacedLine},
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, HashMap, hash_map::Entry},
    sync::Arc,
};

/// The ink of two lines can touch by this much, in pixels.
const TOUCH: f64 = 0.5;
const NONE: f64 = f64::NEG_INFINITY;
/// A pixel covered by less than this, of 255, has no ink.
const FAINT: f64 = 32.;

/// A line whose vowel marks meet those of the line above, or its letters.
/// Each paragraph is told once for a column.
#[derive(Clone, Debug, PartialEq)]
pub struct VowelNotice {
    /// Words of the lower line.
    pub text: Arc<str>,
    /// Distance between the two baselines, in ems.
    pub pitch_em: f64,
    /// Distance that their ink takes.
    pub needed_em: f64,
    /// The paragraph of the lower line.
    pub source: Option<SourceRange>,
    /// Zero-based page.
    pub page: usize,
}

/// Whether a character is a vowel mark or a sign of the Quran.
pub(crate) fn vowel(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{8ca}'..='\u{8ff}') && c != '\u{8e2}'
        || matches!(c, '\u{6d6}'..='\u{6ed}') && !matches!(c, '\u{6dd}' | '\u{6de}' | '\u{6e5}' | '\u{6e6}' | '\u{6e9}')
}

/// How much of each pixel some ink covers, from the signed area at the right
/// of every side of its outline.
#[derive(Default)]
struct Coverage {
    width: usize,
    height: usize,
    /// Range of rows crossed by this glyph, before the next blend.
    touched: std::ops::Range<usize>,
    /// The area of the glyph being drawn.
    area: Vec<f32>,
    /// What the glyphs drawn so far cover.
    ink: Vec<f32>,
}
impl Coverage {
    fn reset(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.touched = height..0;
        // A side at the last pixel spends area in the next one.
        let count = (width + 2) * height;
        // close() already cleared every cell to which a side contributed.
        self.area.resize(count, 0.);
        self.ink.clear();
        self.ink.resize(count, 0.);
    }

    fn side(&mut self, a: Point, b: Point) {
        if a.y == b.y {
            return;
        }
        let (sign, a, b) = if a.y < b.y { (1., a, b) } else { (-1., b, a) };
        let slope = (b.x - a.x) / (b.y - a.y);
        let (first, last) = (a.y.max(0.), b.y.min(self.height as f64));
        let stride = self.width + 2;
        let rows = first as usize..last.ceil().max(0.) as usize;
        if rows.is_empty() {
            return;
        }
        self.touched.start = self.touched.start.min(rows.start);
        self.touched.end = self.touched.end.max(rows.end);
        for row in rows {
            let (top, bottom) = (first.max(row as f64), last.min(row as f64 + 1.));
            let depth = (bottom - top) * sign;
            let at = |y: f64| (a.x + (y - a.y) * slope).clamp(0., self.width as f64);
            let (x, y) = (at(top), at(bottom));
            let (left, right) = (x.min(y), x.max(y));
            let cells = &mut self.area[row * stride..(row + 1) * stride];
            let (from, to) = (left as usize, (right.ceil() as usize).max(left as usize + 1));
            // What each pixel has at the right of the side, up to its own end.
            let mut before = 0.;
            for (i, cell) in cells[from..=to].iter_mut().enumerate() {
                let end = (from + i + 1) as f64;
                let covered = if right - left < 1e-9 {
                    (end - left).clamp(0., 1.)
                } else {
                    let over = |x: f64| {
                        let x = x.clamp(left, right) - left;
                        x * x / (2. * (right - left))
                    };
                    // The part of the side already passed, and all of it
                    // once the pixel is past its end.
                    let whole = |x: f64| over(x) + (x - right).max(0.);
                    whole(end) - whole(end - 1.)
                };
                *cell += ((covered - before) * depth) as f32;
                before = covered;
            }
        }
    }

    /// The glyph is complete.
    fn close(&mut self) {
        let stride = self.width + 2;
        for row in self.touched.clone() {
            let at = row * stride..(row + 1) * stride;
            let mut sum = 0.;
            for (area, ink) in self.area[at.clone()].iter_mut().zip(&mut self.ink[at]) {
                sum += std::mem::take(area);
                *ink = 1. - (1. - *ink) * (1. - sum.abs().min(1.));
            }
        }
        self.touched = self.height..0;
    }
}

/// Runs in the same visual position as the line, cheap to compare before
/// examining glyphs. A word can meet a mark above it and another below.
struct Word<'a> {
    from: f64,
    to: f64,
    marked: bool,
    line: &'a Line,
    run: &'a GlyphRun,
    ink: OnceCell<Ink>,
}

/// How far the ink reaches above and below the baseline at each pixel.
/// The last pixel is as deep as the part of it that is covered.
#[derive(Default)]
struct Ink {
    start: i64,
    columns: Vec<[f64; 2]>,
}

impl Word<'_> {
    /// The room that the ink of this word and that of one above it take,
    /// where they stand over each other.
    fn need(&self, above: &Self, outlines: &mut Outlines<'_>) -> f64 {
        let lower = self.ink.get_or_init(|| outlines.ink(self.line, self.run));
        let upper = above.ink.get_or_init(|| outlines.ink(above.line, above.run));
        let mut need = NONE;
        for (i, column) in lower.columns.iter().enumerate().filter(|(_, c)| c[0] != NONE) {
            let x = self.from + (lower.start + i as i64) as f64 - above.from - upper.start as f64;
            let end = ((x + 1.).ceil() as i64).min(upper.columns.len() as i64 - 1);
            for k in (x.floor() as i64).max(0)..=end {
                need = need.max(column[0] + upper.columns[k as usize][1]);
            }
        }
        need
    }
}

/// The sides of an outline, in the units of its font.
type Sides = Arc<[(Point, Point)]>;

struct Outlines<'a> {
    cache: GlyphCache,
    sides: HashMap<(FontId, u16), Option<Sides>>,
    view: &'a Snapshot,
    /// Highest and lowest point of each glyph, in ems.
    heights: HashMap<(FontId, u16), (f64, f64)>,
    // Reuse the transformed sides and pixel buffers one word at a time.
    sides_in_word: Vec<(Point, Point)>,
    glyph_ends: Vec<usize>,
    coverage: Coverage,
}

impl Outlines<'_> {
    fn heights(&mut self, font: FontId, glyph: u16) -> (f64, f64) {
        match self.heights.entry((font, glyph)) {
            Entry::Occupied(known) => *known.get(),
            Entry::Vacant(place) => {
                let em = self.view.fonts().get(font).map_or(1000., |f| f64::from(f.metrics().units_per_em.max(1)));
                let path = self.cache.outline(font, glyph).unwrap_or_default();
                let ys = path.iter().flat_map(points).map(|p| p.y / em);
                *place.insert(ys.fold((0., 0.), |(low, high): (f64, f64), y| (low.min(y), high.max(y))))
            }
        }
    }

    /// How far a line can reach at most over and under its baseline.
    fn limits(&mut self, line: &Line) -> [f64; 2] {
        let mut out = [0f64; 2];
        for run in line.runs.iter().filter(|r| !r.space) {
            for g in &line.glyphs[run.glyphs.clone()] {
                let (low, high) = self.heights(run.font, g.id);
                let shift = line.baseline - g.origin.y;
                out[0] = out[0].max(high * run.size + shift);
                out[1] = out[1].max(-low * run.size - shift);
            }
        }
        out
    }

    /// Only paint words that overlap and belong to a pair with a mark.
    fn ink(&mut self, line: &Line, run: &GlyphRun) -> Ink {
        let Some(face) = self.view.fonts().get(run.font) else { return Ink::default() };
        let units = face.metrics().units_per_em;
        let edges = &mut self.sides_in_word;
        edges.clear();
        self.glyph_ends.clear();
        let (mut x0, mut x1) = (f64::MAX, f64::MIN);
        let (mut y0, mut y1) = (f64::MAX, f64::MIN);
        for g in &line.glyphs[run.glyphs.clone()] {
            let known = self.sides.entry((run.font, g.id)).or_insert_with(|| {
                let mut sides = vec![];
                trace(&self.cache.outline(run.font, g.id).ok()?, |a, b| sides.push((a, b)));
                Some(sides.into())
            });
            let Some(sides) = known else { continue };
            let place = run.placement(g, units);
            let to = |p: Point| {
                let p = place.apply(p);
                Point::new(p.x - run.start, p.y - line.baseline)
            };
            edges.reserve(sides.len());
            for &(a, b) in sides.iter() {
                let p = to(a);
                x0 = x0.min(p.x);
                x1 = x1.max(p.x);
                y0 = y0.min(p.y);
                y1 = y1.max(p.y);
                edges.push((p, to(b)));
            }
            self.glyph_ends.push(edges.len());
        }
        let mut word = Ink::default();
        // A line of a book has some hundreds of pixels.
        if x1 >= x0 && x1 - x0 < 100_000. && y1 - y0 < 10_000. {
            let (x0, top) = (x0.floor(), y0.floor());
            let ink = &mut self.coverage;
            ink.reset((x1.ceil() - x0) as usize, (y1.ceil() - top) as usize);
            let mut start = 0;
            for &end in &self.glyph_ends {
                for (a, b) in &edges[start..end] {
                    let to = |p: &Point| Point::new(p.x - x0, p.y - top);
                    ink.side(to(a), to(b));
                }
                ink.close();
                start = end;
            }
            word.start = x0 as i64;
            word.columns.extend((0..ink.width).map(|x| {
                let at = |y: usize| (f64::from(ink.ink[y * (ink.width + 2) + x]) * 255.).round();
                let mut inked = (0..ink.height).filter(|&y| at(y) >= FAINT);
                let Some(first) = inked.next() else { return [NONE; 2] };
                let last = inked.next_back().unwrap_or(first);
                let depth = |y: usize| at(y) / 255.;
                [depth(first) - 1. - (first as f64 + top), last as f64 + top + depth(last)]
            }));
        }
        word
    }
}

fn points(e: &PathElement) -> impl Iterator<Item = Point> + use<> {
    let list = match *e {
        PathElement::Move(a) | PathElement::Line(a) => [Some(a), None, None],
        PathElement::Quad(a, b) => [Some(a), Some(b), None],
        PathElement::Cubic(a, b, c) => [Some(a), Some(b), Some(c)],
        PathElement::Close => [None; 3],
    };
    list.into_iter().flatten()
}

fn quad(a: Point, [b, c, _]: [Point; 3], t: f64) -> Point {
    let (u, v, w) = ((1. - t) * (1. - t), 2. * t * (1. - t), t * t);
    Point::new(u * a.x + v * b.x + w * c.x, u * a.y + v * b.y + w * c.y)
}

fn cubic(a: Point, [b, c, d]: [Point; 3], t: f64) -> Point {
    let s = 1. - t;
    let k = [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t];
    let sum = |f: fn(Point) -> f64| k[0] * f(a) + k[1] * f(b) + k[2] * f(c) + k[3] * f(d);
    Point::new(sum(|p| p.x), sum(|p| p.y))
}

/// The sides of an outline. A curve is followed by eight straight pieces,
/// which stay within a hundredth of a pixel at the size of a text.
fn trace(path: &[PathElement], mut side: impl FnMut(Point, Point)) {
    const PIECES: u32 = 8;
    let (mut pen, mut first) = (Point::default(), Point::default());
    for e in path {
        let (from, curve) = match *e {
            PathElement::Move(p) => {
                (pen, first) = (p, p);
                continue;
            }
            PathElement::Line(p) => {
                side(pen, p);
                pen = p;
                continue;
            }
            PathElement::Close => {
                side(pen, first);
                pen = first;
                continue;
            }
            PathElement::Quad(b, c) => {
                let a = pen;
                pen = c;
                (a, [b, c, c])
            }
            PathElement::Cubic(b, c, d) => {
                let a = pen;
                pen = d;
                (a, [b, c, d])
            }
        };
        let mut last = from;
        for i in 1..=PIECES {
            let t = f64::from(i) / f64::from(PIECES);
            let next = if matches!(e, PathElement::Quad(..)) { quad(from, curve, t) } else { cubic(from, curve, t) };
            side(last, next);
            last = next;
        }
    }
}

/// For each UTF-16 unit, whether its word has a mark. None without marks.
fn words(line: &Line) -> Option<Vec<bool>> {
    if !line.text.chars().any(vowel) {
        return None;
    }
    let mut out = Vec::with_capacity(line.text.len());
    for word in line.text.split_inclusive(char::is_whitespace) {
        let marked = word.chars().any(vowel);
        out.extend(std::iter::repeat_n(marked, word.utf16_len()));
    }
    Some(out)
}

struct Row<'a> {
    fragment: usize,
    f: &'a Fragment,
    line: &'a PlacedLine,
    marked: Option<Vec<bool>>,
    words: OnceCell<Vec<Word<'a>>>,
}

impl<'a> Row<'a> {
    fn words(&self) -> &[Word<'a>] {
        self.words.get_or_init(|| {
            let line = &self.line.line;
            let left = self.line.bounds.x + line.alignment;
            let mut out = vec![];
            for run in line.runs.iter().filter(|r| !r.space && r.equation.is_none()) {
                let from = left + run.start;
                let marked = self.marked.as_ref().is_some_and(|marks| {
                    line.glyphs[run.glyphs.clone()].iter().any(|g| marks.get(g.cluster as usize) == Some(&true))
                });
                out.push(Word { from, to: from + run.advance, marked, line, run, ink: OnceCell::new() });
            }
            out.sort_by(|a, b| a.from.total_cmp(&b.from));
            out
        })
    }
}

impl Snapshot {
    /// Lines whose vowel marks meet the ink of the line above or below.
    pub fn vowel_notices(&self) -> Vec<VowelNotice> {
        self.vowel_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Self::vowel_notices].
    pub fn vowel_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<VowelNotice>> {
        let pages: Vec<_> = self.pages().collect();
        let tool = || Outlines {
            cache: GlyphCache::new(self.fonts(), 4 << 20),
            sides: HashMap::new(),
            view: self,
            heights: HashMap::new(),
            sides_in_word: Vec::new(),
            glyph_ends: Vec::new(),
            coverage: Coverage::default(),
        };
        let workers = if pages.len() < 32 { 1 } else { crate::parallel::workers() };
        let found = crate::parallel::map(&pages, workers, tool, |outlines, page| {
            if cancel.is_cancelled() { vec![] } else { self.vowels_of(page, outlines) }
        });
        cancel.check()?;
        Ok(found.into_iter().flatten().collect())
    }

    fn vowels_of(&self, page: &crate::vdt::Page, outlines: &mut Outlines<'_>) -> Vec<VowelNotice> {
        let round = |n: f64| (n * 1000.).round() / 1000.;
        let mut out = vec![];
        let mut columns = BTreeMap::<usize, Vec<Row<'_>>>::new();
        for (fragment, f) in page.fragments.iter().enumerate() {
            let designed = f.callout.is_some() || page.heading_band(fragment).is_some();
            if f.hidden || f.object.is_some() || designed {
                continue;
            }
            let lines = f.lines.iter().filter(|l| l.role.is_text() && !l.line.writing.vertical());
            let rows = lines.map(|line| Row { fragment, f, line, marked: words(&line.line), words: OnceCell::new() });
            columns.entry(f.column).or_default().extend(rows);
        }
        for rows in columns.values_mut().filter(|rows| rows.iter().any(|r| r.marked.is_some())) {
            rows.sort_by(|a, b| a.line.baseline().total_cmp(&b.line.baseline()));
            let mut told = None;
            for i in 1..rows.len() {
                let (a, b) = (&rows[i - 1], &rows[i]);
                let pitch = b.line.baseline() - a.line.baseline();
                if a.marked.is_none() && b.marked.is_none() || told == Some(b.fragment) || pitch <= 0. {
                    continue;
                }
                let most = outlines.limits(&b.line.line)[0] + outlines.limits(&a.line.line)[1];
                if most <= pitch + TOUCH {
                    continue;
                }
                let (above, below) = (a.words(), b.words());
                let mut need = NONE;
                for lower in below.iter().filter(|w| w.to > w.from) {
                    let meets = |w: &&Word| w.to > w.from && w.from < lower.to && w.to > lower.from;
                    for upper in above.iter().filter(meets).filter(|w| w.marked || lower.marked) {
                        need = need.max(lower.need(upper, outlines));
                    }
                }
                if need <= pitch + TOUCH {
                    continue;
                }
                told = Some(b.fragment);
                let em = b.line.line.runs.first().map_or(1., |r| r.size);
                out.push(VowelNotice {
                    text: b.line.text().into(),
                    pitch_em: round(pitch / em),
                    needed_em: round(need / em),
                    source: self.piece_source(b.f),
                    page: page.index,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_pixels_are_cleared_between_runs_and_accumulate_in_glyph_order() {
        let mut pixels = Coverage::default();
        for (width, height) in [(19, 13), (4, 3), (6, 9), (34, 30)] {
            pixels.reset(width, height);
            let mut reference = vec![0f32; (width + 2) * height];
            for y in [0.2, 2.3, 0.4, -0.5, 6.7, 11., 0.2] {
                let a = Point::new(0.7, y);
                let b = Point::new(2.9, y + 1.8);
                let c = Point::new(4.5, y - 0.1);
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    pixels.side(p, q);
                }
                // Compare with a complete scan of all rows for every glyph.
                let stride = width + 2;
                for (area, ink) in pixels.area.chunks(stride).zip(reference.chunks_mut(stride)) {
                    let mut sum = 0f32;
                    for (edge, pixel) in area.iter().zip(ink) {
                        sum += edge;
                        *pixel = 1. - (1. - *pixel) * (1. - sum.abs().min(1.));
                    }
                }
                pixels.close();
                assert_eq!(pixels.ink, reference);
                assert!(pixels.area.iter().all(|n| *n == 0.));
            }
        }
    }
}
