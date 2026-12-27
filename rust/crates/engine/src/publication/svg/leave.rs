//! Letters that a drawing leaves to the text over it. They have to be
//! upright and whole on the page, with nothing painted over them later.
use super::{Brush, Command, Owner, Path, PathElement, Rect, Transform, Writer};
use crate::{GlyphRun, LetterInk, paint::Blend, paragraph::Line};
use std::{ops::Range, sync::Arc};

struct Frame {
    map: Transform,
    /// Nothing around turns, cuts, mixes or fades the letters.
    plain: bool,
    clip: Option<Rect>,
    /// The line, with the addresses of its runs.
    line: Option<(Arc<Line>, Range<usize>)>,
}
#[derive(Default)]
pub(in crate::publication) struct Frames {
    on: bool,
    stack: Vec<Frame>,
    /// Address of the last run with a halo.
    halo: usize,
    /// Where each open group of the drawing starts, and where its content.
    groups: Vec<[usize; 2]>,
}
impl Frames {
    pub fn start(&mut self, on: bool) {
        *self = Self { on, ..Self::default() };
    }
}

fn hull(path: &[PathElement]) -> Option<Rect> {
    let points = path.iter().flat_map(|e| match *e {
        PathElement::Move(p) | PathElement::Line(p) => [Some(p), None, None],
        PathElement::Quad(p, q) => [Some(p), Some(q), None],
        PathElement::Cubic(p, q, r) => [Some(p), Some(q), Some(r)],
        PathElement::Close => [None; 3],
    });
    points.flatten().map(|p| Rect::new(p.x, p.y, 0., 0.)).reduce(Rect::union)
}

impl Frames {
    /// Follow the groups of a page. Returns the line of the letters that
    /// stand as they are, with the area of their ink.
    pub fn step(&mut self, op: &Command<'_>) -> Option<(&Arc<Line>, Rect)> {
        match op {
            Command::Push(g) => {
                let around = self.stack.last();
                let (map, plain, clip) = around.map_or((Transform::IDENTITY, true, None), |f| (f.map, f.plain, f.clip));
                let own = g.clip.map(|c| g.transform.then(map).bounds(c));
                let plain = plain
                    && g.transform == Transform::IDENTITY
                    && g.opacity >= 1.
                    && g.blend == Blend::Normal
                    && g.mask().is_none()
                    && g.contour_clip().is_none();
                let line = match g.owner {
                    Owner::Line(_, l) => Some(&l.line),
                    Owner::Reading(_, _, part) => Some(&part.line),
                    _ => None,
                };
                let clip = match (clip, own) {
                    (Some(a), Some(b)) => Some(a.intersection(b).unwrap_or_default()),
                    (a, b) => a.or(b),
                };
                let runs = line.map(|l| l.runs.as_ptr_range()).map(|r| r.start as usize..r.end as usize);
                let line = line.cloned().zip(runs);
                self.stack.push(Frame { map: g.transform.then(map), plain, clip, line });
            }
            Command::Pop => _ = self.stack.pop(),
            Command::Halo(letters, ..) => self.halo = address(letters.run),
            Command::Glyphs(letters) if letters.ink == LetterInk::Filled => {
                let at = address(letters.run);
                let frame = self.stack.last().filter(|f| f.plain && self.halo != at)?;
                let (line, _) = frame.line.as_ref().filter(|(_, runs)| runs.contains(&at))?;
                let ink = letters.run.ink?.translate(letters.origin);
                return frame.clip.is_none_or(|c| c.union(ink) == c).then_some((line, ink));
            }
            _ => (),
        }
        None
    }

    /// Whether a mark lies over an area of the page. The rules and bands of
    /// a line go with its letters, and a hairline beside letters is not over
    /// them. Neither is a frame around them, of which only the sides count.
    pub fn over(&self, op: &Command<'_>, under: impl Fn(Rect) -> bool) -> bool {
        let frame = self.stack.last();
        if frame.is_some_and(|f| f.line.is_some()) {
            return false;
        }
        let on_page = |mark: Rect| {
            let Some(frame) = frame else { return Some(mark) };
            let mark = frame.map.bounds(mark);
            frame.clip.map_or(Some(mark), |c| mark.intersection(c))
        };
        let mark = match op {
            Command::Path(Path::Rect(r), Brush::Stroke(_, w) | Brush::RoundStroke(_, w)) => {
                let (out, w) = (r.expand(w / 2.), *w);
                let sides = [
                    Rect::new(out.x, out.y, out.width, w),
                    Rect::new(out.x, out.bottom() - w, out.width, w),
                    Rect::new(out.x, out.y, w, out.height),
                    Rect::new(out.right() - w, out.y, w, out.height),
                ];
                return sides.into_iter().filter_map(on_page).any(under);
            }
            Command::Path(Path::Rect(r), _) | Command::Vector(r, ..) => Some(*r),
            Command::Path(Path::Contours(c), _) => hull(c),
            Command::Shape(s) => hull(&s.path),
            Command::Image(i) => Some(i.destination()),
            _ => None,
        };
        mark.and_then(on_page).is_some_and(under)
    }
}

fn address(run: &GlyphRun) -> usize {
    std::ptr::from_ref(run) as usize
}

impl Writer<'_> {
    /// Notes that a group has just opened at `start` of the drawing.
    pub(super) fn opened(&mut self, start: usize) {
        self.frames.groups.push([start, self.body.len()]);
    }
    /// Takes away the group that ends here if it has nothing to show,
    /// because its letters are in the page. Nobody hears its label.
    pub(super) fn vacant(&mut self) -> bool {
        let Some([start, inside]) = self.frames.groups.pop() else { return false };
        let vacant = self.paths.left.is_some() && self.body.len() == inside;
        if vacant {
            self.body.truncate(start);
        }
        vacant
    }
    /// Returns true for the letters that this drawing does not have.
    pub(super) fn leaves(&mut self, op: &Command<'_>) -> bool {
        let Some((live, left)) = self.paths.left.as_mut().filter(|_| self.frames.on) else { return false };
        if let Some((line, area)) = self.frames.step(op) {
            let Command::Glyphs(letters) = op else { return false };
            return live.draws(line, letters.run).is_some_and(|way| left.add(line, letters, area, way));
        }
        if !left.is_empty() && self.frames.over(op, |mark| left.under(mark)) {
            left.spoil();
        }
        false
    }
}
