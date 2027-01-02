//! The mirror bleed. The design is drawn to a margin past the trim, and the
//! rest of the bleed, or the turn-in of a case, is the edge of the design
//! folded outward again and again like a strip of paper.
use super::read::n3 as n;
use super::sheet::Sheet;
use crate::Rect;
use std::fmt::Write;

/// How far each band goes past its edges, so that no line opens between
/// two of them.
const SEAM: f64 = 0.1;
const MOST: u32 = 16;
/// A narrower margin would be cut in slivers.
const LEAST: f64 = 2.;

/// A part of an axis and what fills it: `x' = scale · x + shift`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    from: f64,
    to: f64,
    scale: f64,
    shift: f64,
}

struct Axis {
    /// The bands before the design, the design and those after it.
    bands: Vec<Band>,
    middle: usize,
    capped: bool,
}

impl Axis {
    fn new(start: f64, length: f64, sheet: f64, margin: f64) -> Self {
        let d = if margin.is_finite() { margin.max(LEAST) } else { LEAST };
        let (a, b) = ((start - d).max(0.), (start + length + d).min(sheet));
        let mut bands = Vec::new();
        for i in 1..=MOST {
            let (k, to) = (f64::from(i), a - f64::from(i - 1) * d);
            if to <= 1e-6 {
                break;
            }
            let (scale, shift) = if i % 2 == 1 { (-1., 2. * a - (k - 1.) * d) } else { (1., -k * d) };
            bands.push(Band { from: (a - k * d).max(0.), to, scale, shift });
        }
        let middle = bands.len();
        let mut capped = bands.last().is_some_and(|band| band.from > 1e-6);
        bands.push(Band { from: a, to: b, scale: 1., shift: 0. });
        for i in 1..=MOST {
            let (k, from) = (f64::from(i), b + f64::from(i - 1) * d);
            if from >= sheet - 1e-6 {
                break;
            }
            let (scale, shift) = if i % 2 == 1 { (-1., 2. * b + (k - 1.) * d) } else { (1., k * d) };
            bands.push(Band { from, to: (b + k * d).min(sheet), scale, shift });
        }
        capped |= bands.last().is_some_and(|band| band.to < sheet - 1e-6);
        Self { bands, middle, capped }
    }
}

/// A picture of the sheet with the design folded into every band.
pub(super) struct Mirror {
    pub svg: String,
    /// The bands ended before the sheet did.
    pub capped: bool,
}

/// `None` when the margin reaches the edge of the sheet.
pub(super) fn fold(sheet: &Sheet, margin: f64, content: &str, defs: &str) -> Option<Mirror> {
    let Rect { x, y, width, height } = sheet.trim;
    let across = Axis::new(x, width, sheet.width, margin);
    let down = Axis::new(y, height, sheet.height, margin);
    if across.bands.len() + down.bands.len() == 2 {
        return None;
    }
    let mut clips = String::new();
    let mut uses = String::new();
    let mut count = 0;
    for (i, a) in across.bands.iter().enumerate() {
        for (j, b) in down.bands.iter().enumerate() {
            if (i, j) == (across.middle, down.middle) {
                continue;
            }
            let area = Rect::new(a.from, b.from, a.to - a.from, b.to - b.from).expand(SEAM);
            let (x, y, w, h) = (n(area.x), n(area.y), n(area.width), n(area.height));
            _ = write!(
                clips,
                "<clipPath id=\"mb{count}\" clipPathUnits=\"userSpaceOnUse\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"/></clipPath>"
            );
            let matrix = format!("{} 0 0 {} {} {}", a.scale, b.scale, n(a.shift), n(b.shift));
            _ = write!(
                uses,
                "<g clip-path=\"url(#mb{count})\"><g transform=\"matrix({matrix})\"><use href=\"#mirror-content\"/></g></g>"
            );
            count += 1;
        }
    }
    let (w, h) = (n(sheet.width), n(sheet.height));
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\
         <defs>{defs}{clips}<g id=\"mirror-content\">{content}</g></defs>{uses}</svg>"
    );
    Some(Mirror { svg, capped: across.capped || down.capped })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_in_is_folded_in_strips() {
        let mut axis = Axis::new(15., 100., 130., 5.);
        axis.bands.sort_by(|a, b| a.from.total_cmp(&b.from));
        let from: Vec<_> = axis.bands.iter().map(|band| (band.from, band.to, band.scale)).collect();
        assert_eq!(from, [(0., 5., 1.), (5., 10., -1.), (10., 120., 1.), (120., 125., -1.), (125., 130., 1.)]);
        for pair in axis.bands.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            // Both sides of a seam show the same point of the design.
            let source = |band: &Band| (b.from - band.shift) / band.scale;
            assert!((source(a) - source(b)).abs() < 1e-9, "{b:?}");
        }
        assert!(!axis.capped && Axis::new(50., 10., 70., 1.).capped);
        assert_eq!(Axis::new(3., 10., 16., 5.).bands.len(), 1);
    }
}
