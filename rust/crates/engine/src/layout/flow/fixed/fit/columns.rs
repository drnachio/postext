//! Balance an isolated frame as one measured stack. A break has two
//! coordinates because space between paragraphs disappears at a column
//! boundary. The original items and their paragraph-local line ordinals
//! remain the source of every placement and continuation.
use super::{Contents, Cursor, EPS, Item, depth, range};
use crate::{layout::flow::fixed::Format, vdt::Role};

#[derive(Clone, Copy)]
struct Cut {
    at: Cursor,
    bottom: f64,
    resume: f64,
}

struct Galley {
    allowed: Vec<Cut>,
    top: f64,
    bottom: f64,
}

impl Galley {
    fn new(story: &[Item], stack: &Contents, format: &Format, continuing: bool) -> Self {
        let (before, after) =
            if continuing { (format.child_min, format.child_min) } else { (format.body.widows, format.body.orphans) };
        let mut allowed = Vec::new();
        let top = stack.pieces.first().map_or(0., |p| p.y);
        let mut previous = None;
        for part in &stack.pieces {
            let item = &story[part.item];
            if let Some(bottom) = previous {
                let at = Cursor { item: part.item, line: part.lines.start };
                allowed.push(Cut { at, bottom, resume: part.y });
            }
            let heading = matches!(item.role, Role::Heading(_));
            previous = (!(heading && format.keep_heading)).then_some(part.y + part.height);
            if !item.splittable() || matches!(item.role, Role::Formula | Role::Score) {
                continue;
            }
            let mut bottom = part.y;
            for l in part.lines.clone() {
                bottom += depth(item, l..l + 1);
                if l + 1 - part.lines.start >= before && part.lines.end - (l + 1) >= after {
                    allowed.push(Cut { at: Cursor { item: part.item, line: l + 1 }, bottom, resume: bottom });
                }
            }
        }
        Self { allowed, top, bottom: stack.used }
    }

    // Fill each column up to the furthest permitted break. Keep one
    // short scratch vector across all probes. The last break is the
    // continuation cursor if this is only a prefix of the story.
    fn fill(&self, n: usize, room: f64, cuts: &mut Vec<Cursor>) -> Option<f64> {
        cuts.clear();
        let mut i = 0;
        let mut y = self.top;
        let mut used = 0.0_f64;
        for _ in 0..n {
            if self.bottom - y <= room + EPS {
                return Some(used.max(self.bottom - y));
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

    fn balanced(&self, n: usize, cuts: &mut Vec<Cursor>) -> f64 {
        let mut upper = (self.bottom - self.top).max(0.);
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

pub(super) fn height(story: &[Item], format: &Format) -> f64 {
    let end = Cursor { item: story.len(), line: 0 };
    let stack = range(story, Cursor::default(), end);
    Galley::new(story, &stack, format, false).balanced(format.count, &mut Vec::with_capacity(format.count))
}

fn divide(story: &[Item], start: Cursor, format: &Format, room: f64, force: bool) -> Vec<Cursor> {
    let n = format.count;
    let mut end = Cursor { item: story.len(), line: 0 };
    let stack = range(story, start, end);
    let mut cuts = Vec::with_capacity(n);
    let mut galley = Galley::new(story, &stack, format, false);
    let used = galley.balanced(n, &mut cuts);
    if !force && used > room + EPS {
        if !format.split_columns {
            return vec![];
        }
        let fragments = Galley::new(story, &stack, format, true);
        if fragments.fill(n, room, &mut cuts).is_none() {
            let Some(&cut) = cuts.last() else { return vec![] };
            end = cut;
            let prefix = range(story, start, end);
            galley = Galley::new(story, &prefix, format, true);
            if galley.balanced(n, &mut cuts) > room + EPS {
                // A prefix that looked possible using the entire paragraph
                // can lose its final legal cut when measured in isolation.
                return vec![];
            }
        }
    }
    cuts.push(end);
    cuts
}

pub(in crate::layout::flow::fixed) fn deferred(story: &[Item], format: &Format, room: f64) -> bool {
    divide(story, Cursor::default(), format, room, false).is_empty()
}

pub(super) fn place(story: &[Item], at: &mut Cursor, format: &Format, room: f64, force: bool) -> Vec<Contents> {
    let cuts = divide(story, *at, format, room, force);
    let mut result = Vec::with_capacity(cuts.len());
    for to in cuts {
        result.push(range(story, *at, to));
        *at = to;
    }
    result
}
