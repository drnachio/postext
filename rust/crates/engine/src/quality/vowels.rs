//! Vowel marks of Arabic that meet the ink of the next line.
//!
//! The marks stand in the space between the lines, which never grows for
//! them. Two lines are compared word by word, and two words that meet at every
//! pixel along them, as 1.x compares them once painted.
use crate::utf16::Utf16 as _;
use crate::{
    CancellationToken, FontId, Point, Result, Snapshot, SourceRange,
    paint::{GlyphCache, PathElement},
    paragraph::Line,
    vdt::{Fragment, PlacedLine},
};
use std::{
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
struct Coverage {
    width: usize,
    height: usize,
    /// The area of the glyph being drawn.
    area: Vec<f32>,
    /// What the glyphs drawn so far cover.
    ink: Vec<f32>,
}
impl Coverage {
    fn new(width: usize, height: usize) -> Self {
        // A side at the last pixel spends area in the next one.
        let count = (width + 2) * height;
        Self { width, height, area: vec![0.; count], ink: vec![0.; count] }
    }

    fn side(&mut self, a: Point, b: Point) {
        if a.y == b.y {
            return;
        }
        let (sign, a, b) = if a.y < b.y { (1., a, b) } else { (-1., b, a) };
        let slope = (b.x - a.x) / (b.y - a.y);
        let (first, last) = (a.y.max(0.), b.y.min(self.height as f64));
        let stride = self.width + 2;
        for row in first as usize..(last.ceil().max(0.) as usize) {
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
        for (area, ink) in self.area.chunks_mut(self.width + 2).zip(self.ink.chunks_mut(self.width + 2)) {
            let mut sum = 0.;
            for (area, ink) in area.iter_mut().zip(ink) {
                sum += std::mem::take(area);
                *ink = 1. - (1. - *ink) * (1. - sum.abs().min(1.));
            }
        }
    }
}

/// A word, with how far its ink reaches over and under the baseline at each
/// pixel from its start. 1.x reads this off the painted word: the last pixel
/// of a column is as deep as the part of it that is covered.
struct Word {
    from: f64,
    to: f64,
    marked: bool,
    start: i64,
    columns: Vec<[f64; 2]>,
}
impl Word {
    /// The room that the ink of this word and that of one above it take,
    /// where they stand over each other.
    fn need(&self, above: &Self) -> f64 {
        let mut need = NONE;
        for (i, column) in self.columns.iter().enumerate().filter(|(_, c)| c[0] != NONE) {
            let x = self.from + (self.start + i as i64) as f64 - above.from - above.start as f64;
            let end = ((x + 1.).ceil() as i64).min(above.columns.len() as i64 - 1);
            for k in (x.floor() as i64).max(0)..=end {
                need = need.max(column[0] + above.columns[k as usize][1]);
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

    /// The words of a line in their places.
    fn ink(&mut self, placed: &PlacedLine, stands: &[bool]) -> Vec<Word> {
        let line = &placed.line;
        let left = placed.bounds.x + line.alignment;
        let mut out = vec![];
        for run in line.runs.iter().filter(|r| !r.space && r.equation.is_none()) {
            let Some(face) = self.view.fonts().get(run.font) else { continue };
            let units = face.metrics().units_per_em;
            let from = left + run.start;
            let mut glyphs = vec![];
            let mut marked = false;
            for g in &line.glyphs[run.glyphs.clone()] {
                let known = self.sides.entry((run.font, g.id)).or_insert_with(|| {
                    let mut sides = vec![];
                    trace(&self.cache.outline(run.font, g.id).ok()?, |a, b| sides.push((a, b)));
                    Some(sides.into())
                });
                marked |= stands.get(g.cluster as usize).copied().unwrap_or_default();
                let Some(sides) = known else { continue };
                let place = run.placement(g, units);
                let to = |p: Point| {
                    let p = place.apply(p);
                    Point::new(p.x - run.start, p.y - line.baseline)
                };
                glyphs.push(sides.iter().map(|&(a, b)| (to(a), to(b))).collect::<Vec<_>>());
            }
            let ends = || glyphs.iter().flatten().map(|s| s.0);
            let edge = |f: fn(Point) -> f64| ends().map(f).fold((f64::MAX, f64::MIN), |e, v| (e.0.min(v), e.1.max(v)));
            let ((x0, x1), (y0, y1)) = (edge(|p| p.x), edge(|p| p.y));
            let mut word = Word { from, to: from + run.advance, marked, start: 0, columns: vec![] };
            // A line of a book has some hundreds of pixels.
            if x1 >= x0 && x1 - x0 < 100_000. && y1 - y0 < 10_000. {
                let (x0, top) = (x0.floor(), y0.floor());
                let mut ink = Coverage::new((x1.ceil() - x0) as usize, (y1.ceil() - top) as usize);
                for sides in &glyphs {
                    for (a, b) in sides {
                        let to = |p: &Point| Point::new(p.x - x0, p.y - top);
                        ink.side(to(a), to(b));
                    }
                    ink.close();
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
            out.push(word);
        }
        out.sort_by(|a, b| a.from.total_cmp(&b.from));
        out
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
    ink: Option<Vec<Word>>,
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
            let rows = lines.map(|line| Row { fragment, f, line, marked: words(&line.line), ink: None });
            columns.entry(f.column).or_default().extend(rows);
        }
        for rows in columns.values_mut().filter(|rows| rows.iter().any(|r| r.marked.is_some())) {
            rows.sort_by(|a, b| a.line.baseline().total_cmp(&b.line.baseline()));
            let mut told = None;
            for i in 1..rows.len() {
                let (over, under) = rows.split_at_mut(i);
                let (a, b) = (&mut over[i - 1], &mut under[0]);
                let pitch = b.line.baseline() - a.line.baseline();
                if a.marked.is_none() && b.marked.is_none() || told == Some(b.fragment) || pitch <= 0. {
                    continue;
                }
                let most = outlines.limits(&b.line.line)[0] + outlines.limits(&a.line.line)[1];
                if most <= pitch + TOUCH {
                    continue;
                }
                for row in [&mut *a, &mut *b] {
                    if row.ink.is_none() {
                        row.ink = Some(outlines.ink(row.line, row.marked.as_deref().unwrap_or_default()));
                    }
                }
                let (Some(above), Some(below)) = (&a.ink, &b.ink) else { continue };
                let mut need = NONE;
                for lower in below.iter().filter(|w| w.to > w.from) {
                    let meets = |w: &&Word| w.to > w.from && w.from < lower.to && w.to > lower.from;
                    for upper in above.iter().filter(meets).filter(|w| w.marked || lower.marked) {
                        need = need.max(lower.need(upper));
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
