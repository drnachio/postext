//! Backend-independent panel clips, solid borders and deterministic rough strokes.
use super::{
    BorderStyle, PanelBox,
    polygon::{edges, length},
};
use crate::{Error, PathElement, Point, Result, paint::rounded};
use std::{
    fmt::{self, Write},
    sync::Arc,
};

const VERTEX_LIMIT: usize = 1 << 20;

/// A panel's clip and optional border in physical coordinates.
/// A solid border shares the clip's allocation. A rough stroke is
/// independent of the clip so it cannot change the image crop.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelPaths {
    /// Closed clip for the background and ordinary art.
    pub clip: Arc<[PathElement]>,
    /// Closed stroke to draw after restoring the clip.
    pub border: Option<Arc<[PathElement]>>,
}

fn polygon(vertices: &[Point]) -> Arc<[PathElement]> {
    let Some((&start, rest)) = vertices.split_first() else { return Arc::default() };
    std::iter::once(PathElement::Move(start))
        .chain(rest.iter().copied().map(PathElement::Line))
        .chain(std::iter::once(PathElement::Close))
        .collect()
}

// The exchange seed hashes UTF-16 code units, including both halves of
// an astral scalar. Stream the decimal indices directly into the hash.
struct Seed(u32);
impl Write for Seed {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        for unit in value.encode_utf16() {
            self.0 = (self.0 ^ u32::from(unit)).wrapping_mul(0x01000193);
        }
        Ok(())
    }
}

pub(super) fn seeded(seed: &str, suffix: &str) -> impl FnMut() -> f64 + use<> {
    let mut hash = Seed(0x811c9dc5);
    let _ = hash.write_str(seed);
    let _ = hash.write_str(suffix);
    random(hash.0)
}

pub(super) fn noise(state: u32) -> impl FnMut() -> f64 {
    let mut next = random(state.max(1));
    move || next() * 2. - 1.
}

fn random(mut state: u32) -> impl FnMut() -> f64 {
    move || {
        state = state.wrapping_add(0x6d2b79f5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.
    }
}

pub(super) fn rough(vertices: &[Point], seed: u32, amplitude: f64, step: f64) -> Result<Vec<Point>> {
    if !amplitude.is_finite() || !step.is_finite() || step <= 0. {
        return Err(Error::Layout("invalid rough stroke".into()));
    }
    let count = |len: f64| (len / step).round().max(1.) as usize;
    let mut total = 0;
    for (a, b) in edges(vertices) {
        let len = length(b - a);
        if !len.is_finite() || !a.x.is_finite() || !a.y.is_finite() {
            return Err(Error::Layout("invalid rough stroke coordinates".into()));
        }
        let n = count(len);
        if n > VERTEX_LIMIT - total {
            return Err(Error::Limit("comic stroke vertices"));
        }
        total += n;
    }
    let mut out = Vec::with_capacity(total);
    let mut next = noise(seed);
    for (a, b) in edges(vertices) {
        let d = b - a;
        let len = length(d);
        let n = count(len);
        out.push(a);
        if n > 1 {
            let nx = -d.y / len;
            let ny = d.x / len;
            for k in 1..n {
                let t = k as f64 / n as f64;
                let jitter = next() * amplitude;
                out.push(Point::new(a.x + t * d.x + nx * jitter, a.y + t * d.y + ny * jitter));
            }
        }
    }
    Ok(out)
}

impl PanelBox {
    /// Rough vertices for this panel. Pass the absolute position of the
    /// start of its enclosing script in UTF-16 code units. Original corners
    /// remain fixed. The final edge closes back to the first point.
    pub fn rough_border(&self, script_start: usize) -> Result<Vec<Point>> {
        let start = script_start.checked_add(self.source.start).ok_or(Error::Limit("comic source offset"))?;
        let mut seed = Seed(0x811c9dc5);
        write!(seed, "{}#{}#{}", self.id.as_deref().unwrap_or_default(), self.index, start).unwrap();
        let width = self.border_width;
        rough(&self.polygon, seed.0, width * 0.6, (width * 6.).max(4.))
    }

    /// Return a device-independent clipping path. Rounded panels use
    /// the same quarter-circle approximation as other document frames.
    pub fn outline(&self) -> Arc<[PathElement]> {
        if self.radius > 0. { rounded(self.bounds, self.radius, 0.) } else { polygon(&self.polygon) }
    }

    /// Prepare reusable paths. Pass the absolute UTF-16 start of the script.
    pub fn paths(&self, script_start: usize) -> Result<PanelPaths> {
        let clip = self.outline();
        let border = match self.border_style {
            BorderStyle::None => None,
            _ if self.border_width <= 0. => None,
            BorderStyle::Rough => Some(polygon(&self.rough_border(script_start)?)),
            BorderStyle::Solid => Some(clip.clone()),
        };
        Ok(PanelPaths { clip, border })
    }
}
