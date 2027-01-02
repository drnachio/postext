//! Text on a path. Shaping, font fallback and bidi have already produced
//! the final visual sequence. Only its placement changes here.
mod curve;

use self::curve::Curve;
use super::{Composer, Glyph, GlyphRun, Line};
use crate::{PlacedLine, Point, Rect, Result, Transform};
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript as _};

/// No paragraph wrapping inside a short name.
pub(crate) const OPEN: f64 = 1e6;
const MIN_SCALE: f64 = 0.7;
const TRACK_EM: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    None,
    Tracking,
    Shrink,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Baseline {
    curve: Curve,
    align: f64,
    fit: Fit,
}

/// A cluster's original cell in typographic space, and the same cell's
/// placement relative to the final, axis-aligned line box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bend {
    key: u32,
    start: f64,
    width: f64,
    axes: Transform,
}

impl GlyphRun {
    fn bends(&self) -> &[Bend] {
        self.decor.as_ref().and_then(|d| d.bends.as_deref()).unwrap_or_default()
    }

    /// Whether this run follows a curved or oblique baseline.
    pub fn is_on_path(&self) -> bool {
        !self.bends().is_empty()
    }

    /// From the straight line's pen coordinates to line-local coordinates,
    /// for the entire shaping cluster. Use this for carets and selections.
    /// The drawing origin in [Glyph] is already transformed. For outlines
    /// [Self::placement] also includes scaling and the face's y direction.
    pub fn cluster_transform(&self, glyph: &Glyph) -> Option<Transform> {
        let bends = self.decor.as_ref()?.bends.as_deref()?;
        let i = bends.binary_search_by_key(&glyph.cluster, |b| b.key).ok()?;
        Some(bends[i].axes)
    }
}

impl Line {
    /// A single logical line shaped before it was placed on a path.
    pub fn is_on_path(&self) -> bool {
        self.runs.first().is_some_and(|r| r.decor.as_ref().is_some_and(|d| d.bends.is_some()))
    }

    /// Resolve a pen position on the original straight line. Adjacent clusters
    /// can have different tangents and a tracking gap at the same pen value.
    pub(crate) fn path_axes(&self, pen: f64, previous: bool) -> Option<Transform> {
        if !self.is_on_path() {
            return None;
        }
        let x = if previous { pen - 1e-8 } else { pen + 1e-8 };
        let index = self.glyphs.partition_point(|g| g.pen <= x).saturating_sub(1);
        let run = self.runs.partition_point(|r| r.glyphs.end <= index);
        self.runs.get(run)?.cluster_transform(self.glyphs.get(index)?)
    }

    /// Map the pointer back to the nearest oriented advance cell. A loop
    /// can pass through the same horizontal coordinate several times.
    pub(crate) fn path_projection(&self, p: Point, inside: bool) -> Option<(f64, f64)> {
        self.runs
            .iter()
            .flat_map(GlyphRun::bends)
            .filter_map(|b| {
                let local = b.axes.inverse()?.apply(p);
                let cell = Rect::new(b.start, 0., b.width, self.height);
                let scale = b.axes.factor();
                let distance = cell.distance_squared(local) * scale * scale;
                let center = (local.x - b.start - 0.5 * b.width).abs() * scale;
                Some((distance, center, local.x.clamp(b.start, b.start + b.width)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
            // A click in the empty centre of a circular name belongs to
            // the map. Leave room for half a tracking gap on either side.
            .filter(|(distance, ..)| !inside || *distance <= (0.5 * TRACK_EM * self.height).powi(2))
            .map(|(distance, _, x)| (x, distance))
    }

    pub(super) fn path_bounds(&self) -> Rect {
        self.runs
            .iter()
            .flat_map(GlyphRun::bends)
            .map(|b| b.bounds(self.height))
            .reduce(Rect::union)
            .unwrap_or_default()
    }
}

impl Bend {
    fn bounds(&self, height: f64) -> Rect {
        self.axes.bounds(Rect::new(self.start, 0., self.width, height))
    }
}

struct Cluster {
    bend: Bend,
    em: f64,
    cursive: bool,
    space: bool,
}

impl Cluster {
    fn gap(&self, next: &Self) -> f64 {
        // Tracking a cursive word would open the joints between its letters.
        if (self.cursive || next.cursive) && !self.space && !next.space { 0. } else { self.em.min(next.em) * TRACK_EM }
    }

    fn track(&self, next: &Self, amount: f64) -> f64 {
        let gap = self.gap(next);
        let limit = (self.bend.width + next.bend.width) * 0.25;
        amount.clamp(-limit.min(gap), gap)
    }
}

fn clusters(line: &Line) -> Vec<Cluster> {
    let mut out: Vec<Cluster> = Vec::with_capacity(line.glyphs.len());
    for r in &*line.runs {
        let cursive = line.run_text(r).is_some_and(|s| {
            s.chars().any(|c| {
                !c.is_ascii()
                    && matches!(
                        c.script(),
                        Script::Arabic | Script::Syriac | Script::Mongolian | Script::Nko | Script::Mandaic
                    )
            })
        });
        for g in &line.glyphs[r.glyphs.clone()] {
            if let Some(last) = out.last_mut().filter(|c| c.bend.key == g.cluster) {
                last.bend.width = (g.pen + g.advance - last.bend.start).max(0.);
            } else {
                out.push(Cluster {
                    bend: Bend { key: g.cluster, start: g.pen, width: g.advance.max(0.), axes: Transform::IDENTITY },
                    em: r.size,
                    cursive,
                    space: r.space,
                });
            }
        }
    }
    out
}

impl Baseline {
    pub fn in_points(mut self, dpi: f64) -> Self {
        self.curve.scale(dpi / 72.);
        self
    }

    /// Both IDML readers can pass through the original handles and brackets.
    /// Keep a single sampler for imported paths and directly authored ones.
    pub fn frame(f: &serde_json::Value) -> Option<Self> {
        let mut path = Self::read(f.get("path")?.as_str()?, f["pathAlign"].as_str(), f["pathFit"].as_str())?;
        if let Some(segment) = f.get("pathSegment") {
            let s = segment.as_object()?;
            let number = |key: &str, default| s.get(key).map_or(Some(default), |x| x.as_f64());
            let start = number("start", 0.)?;
            let end = number("end", path.curve.length)?;
            let reverse = s.get("reverse").map_or(Some(false), |x| x.as_bool())?;
            let mut transform = Transform::IDENTITY;
            if let Some(raw) = s.get("transform") {
                let values = raw.as_array().filter(|v| v.len() == 6)?;
                for (n, v) in transform.0.iter_mut().zip(values) {
                    *n = v.as_f64()?;
                }
            }
            path.curve = path.curve.segment(start, end, reverse, transform)?;
        }
        Some(path)
    }

    pub fn read(data: &str, align: Option<&str>, fit: Option<&str>) -> Option<Self> {
        let curve = Curve::parse(data)?;
        let align = match align {
            Some("center") => 0.5,
            Some("end") => 1.,
            _ => 0.,
        };
        let fit = match fit {
            Some("tracking") => Fit::Tracking,
            Some("shrink") => Fit::Shrink,
            _ => Fit::None,
        };
        Some(Self { curve, align, fit })
    }

    fn arrange(&self, line: &Line, cells: &mut [Cluster]) -> (Rect, f64) {
        let room = self.curve.length;
        let width = line.advance.max(0.);
        let scale = if self.fit == Fit::Shrink && width > room { (room / width).max(MIN_SCALE) } else { 1. };
        let count =
            if self.fit == Fit::Tracking { cells.windows(2).filter(|p| p[0].gap(&p[1]) > 0.).count() } else { 0 };
        let tracking = if count > 0 { (room - width) / count as f64 } else { 0. };
        let total = width * scale + cells.windows(2).map(|p| p[0].track(&p[1], tracking)).sum::<f64>();
        let mut start = (room - total).max(0.) * self.align;
        let mut bounds: Option<Rect> = None;
        for i in 0..cells.len() {
            if i > 0 {
                start += cells[i - 1].track(&cells[i], tracking);
            }
            let cell = &mut cells[i].bend;
            let x = cell.start + 0.5 * cell.width;
            let (origin, direction) = self.curve.seat(start + x * scale, cell.width * scale);
            let (a, b) = (direction.x * scale, direction.y * scale);
            cell.axes = Transform::translation(Point::new(-x, -line.baseline))
                .then(Transform([a, b, -b, a, origin.x, origin.y]));
            let area = cell.bounds(line.height);
            bounds = Some(bounds.map_or(area, |r| r.union(area)));
        }
        (bounds.unwrap_or_default(), (total - room).max(0.))
    }

    /// One shaped paragraph. No fragment for each letter, no change to the
    /// paragraph cache and no new allocation for ordinary straight lines.
    pub fn place(&self, worker: &mut Composer, placed: &mut PlacedLine, at: Point) -> Result<Option<f64>> {
        let line = &placed.line;
        if line.writing.vertical()
            || line.glyphs.is_empty()
            || line.is_on_path()
            || line.runs.iter().any(|r| r.chip.is_some() || r.equation.is_some() || r.is_leader())
        {
            return Ok(None);
        }
        let mut cells = clusters(line);
        let (bounds, overflow) = self.arrange(line, &mut cells);
        let shift = Transform::translation(Point::ZERO - bounds.origin());
        let line = Arc::make_mut(&mut placed.line);
        let glyphs = Arc::make_mut(&mut line.glyphs);
        let mut i = 0;
        for r in Arc::make_mut(&mut line.runs) {
            let mut bends = vec![];
            for g in &mut glyphs[r.glyphs.clone()] {
                if cells[i].bend.key != g.cluster {
                    i += 1;
                }
                let mut bend = cells[i].bend;
                bend.axes = bend.axes.then(shift);
                g.origin = bend.axes.apply(g.origin);
                if bends.last().is_none_or(|b: &Bend| b.key != g.cluster) {
                    bends.push(bend);
                }
            }
            bends.sort_unstable_by_key(|b| b.key);
            Arc::make_mut(r.decor.get_or_insert_with(Default::default)).bends = Some(bends.into());
            r.ink = None;
            if !r.space
                && let Some(face) = worker.fonts().get(r.font)
            {
                let units = face.metrics().units_per_em;
                r.measure_ink(&mut worker.worker, glyphs, units)?;
            }
        }
        line.offset = 0.;
        line.alignment = 0.;
        line.measure = self.curve.length;
        line.overfull = overflow > 0.01;
        *placed = PlacedLine::new(bounds.translate(at), placed.line.clone(), placed.role);
        Ok(Some(overflow))
    }
}
