//! A legal column break has two coordinates. A cut at a paragraph
//! boundary discards the following margin. A cut inside a paragraph
//! continues on the same baseline grid. Both the fixed-frame solver
//! and flowing column groups use the same height search and tolerance.
use std::ops::Range;

pub(super) const EPS: f64 = 0.01;

#[derive(Clone, Copy)]
pub(super) struct Cut<T> {
    pub at: T,
    pub bottom: f64,
    pub resume: f64,
}

pub(super) struct Galley<'a, T> {
    pub allowed: &'a [Cut<T>],
    pub extent: Range<f64>,
}

impl<T: Copy> Galley<'_, T> {
    pub fn fill(&self, n: usize, room: f64, cuts: &mut Vec<T>) -> Option<f64> {
        cuts.clear();
        let mut i = 0;
        let mut y = self.extent.start;
        let mut used = 0.0_f64;
        for _ in 0..n {
            if self.extent.end - y <= room + EPS {
                return Some(used.max(self.extent.end - y));
            }
            let from = i;
            while i < self.allowed.len() && self.allowed[i].bottom - y <= room + EPS {
                i += 1;
            }
            if i == from {
                break;
            }
            let cut = self.allowed[i - 1];
            used = used.max(cut.bottom - y);
            cuts.push(cut.at);
            y = cut.resume;
        }
        None
    }

    pub fn balanced(&self, n: usize, cuts: &mut Vec<T>) -> f64 {
        let mut upper = (self.extent.end - self.extent.start).max(0.);
        let mut lower = upper / n as f64 - EPS;
        for _ in 0..40 {
            if upper - lower <= EPS {
                break;
            }
            let mid = 0.5 * (lower + upper);
            if self.fill(n, mid, cuts).is_some() {
                upper = mid;
            } else {
                lower = mid;
            }
        }
        // Return the occupied extent, never the estimate or the probe.
        self.fill(n, upper, cuts).unwrap_or(upper)
    }
}
