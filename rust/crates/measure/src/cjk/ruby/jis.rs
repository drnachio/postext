//! Japanese 1:2:1, start and centre alignment. A jukugo first tries
//! to keep every base in place, borrowing space from its neighbours.
//! If that fails the whole word spreads as a single group.
use super::{Align, Allow, Base, EPS, Placement};

#[derive(Default)]
struct Totals {
    width: f64,
    graphemes: f64,
    reading: f64,
    count: f64,
}

impl Totals {
    fn add(&mut self, b: &Base) {
        self.width += b.width;
        self.graphemes += f64::from(b.graphemes);
        self.reading += b.reading;
        self.count += f64::from(b.count);
    }

    fn place(&self, align: Align, em: f64, allow: Allow) -> Placement {
        let mut p = Placement { width: self.width, ..Default::default() };
        if self.reading <= self.width + EPS {
            let slack = (self.width - self.reading).max(0.);
            p.dx = match align {
                Align::Start => 0.,
                Align::Jis if self.count > 1. => {
                    let unit = slack / self.count;
                    if unit * 0.5 > em + EPS {
                        p.gap = slack / (self.count - 1.);
                        0.
                    } else {
                        p.gap = unit;
                        unit * 0.5
                    }
                }
                _ => slack * 0.5,
            };
            return p;
        }
        let need = self.reading - self.width;
        let (a, b) = (allow.start.max(0.), allow.end.max(0.));
        let (left, right) = if align == Align::Start {
            (0., b.min(need))
        } else {
            let mut l = a.min(need * 0.5);
            let mut r = b.min(need * 0.5);
            let spare = need - l - r;
            if spare > EPS {
                let more = (a - l).min(spare);
                l += more;
                r += (b - r).min(spare - more);
            }
            (l, r)
        };
        let spread = (need - left - right).max(0.);
        p.width += spread;
        p.dx = -left;
        match align {
            Align::Start => {}
            Align::Jis if self.graphemes > 1. => {
                p.tracking = spread / self.graphemes;
                p.inset = p.tracking * 0.5;
            }
            _ => p.inset = spread * 0.5,
        }
        p
    }
}

fn one(b: &Base, align: Align, em: f64, allow: Allow) -> Placement {
    let mut t = Totals::default();
    t.add(b);
    Placement { start: b.start, ..t.place(align, em, allow) }
}

pub(super) fn layout(bases: &[Base], align: Align, allow: Allow, out: &mut [Placement]) {
    let n = bases.len();
    let em = bases[0].em;
    if n == 1 {
        out[0] = one(&bases[0], align, em, allow);
        return;
    }
    if bases.iter().all(|b| b.reading <= b.width + EPS) {
        for (p, b) in out.iter_mut().zip(bases) {
            *p = one(b, align, em, Allow::default());
        }
        return;
    }

    // Work in word coordinates until both edges have been considered.
    let mut total = Totals::default();
    let mut prev = f64::NEG_INFINITY;
    for (i, (b, p)) in bases.iter().zip(out.iter_mut()).enumerate() {
        let x = if align == Align::Start { 0. } else { (b.width - b.reading) * 0.5 };
        let low = if i == 0 { allow.start.max(0.) } else { em };
        p.dx = (total.width + x.max(-low)).max(prev);
        prev = p.dx + b.reading;
        total.add(b);
    }
    let mut end = total.width;
    let mut next = f64::INFINITY;
    let mut fits = true;
    for i in (0..n).rev() {
        let b = &bases[i];
        let high = if i + 1 == n { allow.end.max(0.) } else { em };
        let low = if i == 0 { allow.start.max(0.) } else { em };
        let x = out[i].dx.min((end + high).min(next) - b.reading);
        next = x;
        end -= b.width;
        fits &= x + EPS >= end - low;
        out[i] = Placement { start: b.start, width: b.width, dx: x - end, ..Default::default() };
    }
    if fits {
        return;
    }

    let word = total.place(align, em, allow);
    let spread = word.width - total.width;
    let mut x = word.dx;
    for (i, (b, p)) in bases.iter().zip(out.iter_mut()).enumerate() {
        p.dx = x;
        p.gap = word.gap;
        if spread > EPS {
            if word.tracking > 0. {
                p.width += word.tracking * f64::from(b.graphemes);
                p.inset = word.tracking * 0.5;
                if b.graphemes > 1 {
                    p.tracking = word.tracking;
                }
            } else if align == Align::Start {
                if i + 1 == n {
                    p.width += spread;
                }
            } else {
                if i == 0 {
                    p.width += word.inset;
                    p.inset = word.inset;
                }
                if i + 1 == n {
                    p.width += spread - word.inset;
                }
            }
        }
        x += b.reading + f64::from(b.count) * word.gap - p.width;
    }
}

// Calculate the extra width that would be needed if the line started or
// ended at each cell. Prefix/suffix totals avoid laying out every possible
// split separately. This stays linear even for a very long annotated name.
pub(super) fn growth(bases: &[Base], align: Align, allow: Allow, placed: &[Placement], units: &mut [super::CjkUnit]) {
    let mut tail = Totals::default();
    let mut occupied = 0.;
    let right = allow.end.max(0.);
    for i in (0..bases.len()).rev() {
        tail.add(&bases[i]);
        occupied += placed[i].width;
        units[i].place[0] = (tail.width.max(tail.reading - right) - occupied).max(0.);
    }
    let mut head = Totals::default();
    let mut occupied = 0.;
    let left = allow.start.max(0.);
    // The start-aligned single base cannot spend a leading allowance.
    // In a multi-base word a backward pass can still make a prefix fit.
    let mut tight = f64::NEG_INFINITY;
    let mut possible = true;
    let em = bases[0].em;
    for (i, b) in bases.iter().enumerate() {
        let low = if i == 0 { left } else { em };
        tight = (head.width - low).max(tight) + b.reading;
        head.add(b);
        occupied += placed[i].width;
        let needed = if align != Align::Start {
            head.width.max(head.reading - left)
        } else if i != 0 && possible && tight <= head.width + EPS {
            head.width
        } else {
            head.width.max(head.reading)
        };
        possible &= tight <= head.width + em + EPS;
        units[i].place[1] = (needed - occupied).max(0.);
    }
}
