//! Vowel marks of Arabic that meet the ink of the next line.
//!
//! The marks stand in the space between the lines, which never grows for
//! them. Two lines are compared at every pixel along them, by the outlines of
//! their glyphs, and only where one of the two words has marks.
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

/// How far some ink reaches over and under the baseline at each pixel.
#[derive(Default)]
struct Reach {
    start: i64,
    columns: Vec<[f64; 2]>,
}
impl Reach {
    fn new(from: f64, to: f64) -> Self {
        let start = from.floor();
        // A line of a book has some hundreds of pixels.
        let count = (to.ceil() - start).clamp(0., 100_000.);
        Self { start: start as i64, columns: vec![[NONE; 2]; count as usize] }
    }
    fn mark(&mut self, a: Point, b: Point) {
        let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
        let last = self.columns.len() as i64 - 1;
        let column = |x: f64| (x.floor() as i64 - self.start).clamp(0, last.max(0));
        let slope = if b.x > a.x { (b.y - a.y) / (b.x - a.x) } else { 0. };
        for i in column(a.x)..=column(b.x).min(last) {
            let left = (self.start + i) as f64;
            let y = |x: f64| if b.x > a.x { a.y + (x.clamp(a.x, b.x) - a.x) * slope } else { a.y };
            let ends = if b.x > a.x { [y(left), y(left + 1.)] } else { [a.y, b.y] };
            let [above, below] = &mut self.columns[i as usize];
            for y in ends {
                *above = above.max(-y);
                *below = below.max(y);
            }
        }
    }
    fn at(&self, x: i64, side: usize) -> f64 {
        usize::try_from(x - self.start).ok().and_then(|i| self.columns.get(i)).map_or(NONE, |c| c[side])
    }
    /// The room that the ink of this line and that of the one under it take,
    /// where they stand over each other.
    fn need(&self, under: &Self) -> f64 {
        let columns = under.columns.iter().enumerate().filter(|(_, c)| c[0] != NONE);
        let need = columns.map(|(i, c)| {
            let x = under.start + i as i64;
            c[0] + (x - 1..=x + 1).map(|x| self.at(x, 1)).fold(NONE, f64::max)
        });
        need.fold(NONE, f64::max)
    }
}

/// The ink of a line: all of it, and that of the words with marks.
struct Ink {
    all: Reach,
    marked: Reach,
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

    fn ink(&mut self, placed: &PlacedLine, stands: &[bool]) -> Ink {
        let line = &placed.line;
        let left = placed.bounds.x + line.alignment;
        let end = line.runs.iter().map(|r| r.start + r.advance).fold(line.advance, f64::max);
        // Ink can overhang the ends of its line.
        let reach = || Reach::new(left - line.height, left + end + line.height);
        let mut out = Ink { all: reach(), marked: reach() };
        for run in line.runs.iter().filter(|r| !r.space && r.equation.is_none()) {
            let Some(face) = self.view.fonts().get(run.font) else { continue };
            let units = face.metrics().units_per_em;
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
                    Point::new(p.x + left, p.y - line.baseline)
                };
                let marked = stands.get(g.cluster as usize).copied().unwrap_or_default();
                // Most sides begin where the one before ends.
                let mut last = (Point::default(), to(Point::default()));
                for &(a, b) in sides.iter() {
                    let from = if a == last.0 { last.1 } else { to(a) };
                    last = (b, to(b));
                    out.all.mark(from, last.1);
                    if marked {
                        out.marked.mark(from, last.1);
                    }
                }
            }
        }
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
    ink: Option<Ink>,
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
                let need = above.all.need(&below.marked).max(above.marked.need(&below.all));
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
