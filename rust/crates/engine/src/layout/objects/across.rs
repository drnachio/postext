//! Fit an upright stack across a physical column. This includes both
//! turns on horizontal sheets and pictures in vertical text.
use super::legend::{Legend, Measured};
use crate::{Composer, Rect, Result};

pub(super) struct Fit {
    pub width: f64,
    pub picture: Rect,
    pub legend: Measured,
}

pub(super) fn fit(worker: &mut Composer, legend: &Legend, picture: Rect, maximum: f64, slot: f64) -> Result<Fit> {
    let mut trial = |width: f64| -> Result<Fit> {
        let legend = legend.measure(worker, width)?;
        let room = slot - legend.depths.total(0.);
        let mut w = picture.width.min(width);
        let mut h = picture.height * w / picture.width;
        if h > room + 0.01 && h > 0. {
            let limit = room.max(0.01);
            w *= limit / h;
            h = limit;
        }
        Ok(Fit { width, picture: Rect::new(0., 0., w, h), legend })
    };
    let mut best = trial(maximum.max(1.))?;
    let floor = best.picture.width * 0.75;
    let fits = |b: &Fit| b.picture.height + b.legend.depths.total(0.) <= slot + 0.5 && b.picture.width >= floor;
    for _ in 0..4 {
        let used = best.picture.width;
        if used <= 0. || used >= best.width - 0.5 {
            return Ok(best);
        }
        let next = trial(used.max(1.))?;
        if !fits(&next) {
            break;
        }
        best = next;
    }
    // A narrower caption can wrap, pushing the image below its floor.
    // Keep the last known candidate, even if no smaller one works.
    let mut low = floor.max(1.);
    for _ in 0..12 {
        if best.width - low <= 0.5 {
            break;
        }
        let mid = (low + best.width) / 2.;
        let next = trial(mid)?;
        if fits(&next) {
            best = next;
        } else {
            low = mid;
        }
    }
    Ok(best)
}
