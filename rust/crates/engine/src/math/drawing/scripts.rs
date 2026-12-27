//! Scripts, limits and accents.
use super::*;

const RULE: f64 = 0.06;
const HEIGHT: f64 = 0.442;
/// Distance of an accent from its base, and of a line.
const NEAR: f64 = RULE * 1.75;
const LINE: f64 = 3. * RULE;

impl Node {
    pub(crate) fn movable_limits(&self) -> bool {
        self.attribute("movablelimits") == Some("true")
            || self.name == "mo" && self.attribute("movablelimits") != Some("false") && self.tex.flags & 8 != 0
    }
    fn line_mark(&self) -> bool {
        self.operator(false).unwrap_or(self).text == "―"
    }
    fn accent_mark(&self) -> bool {
        self.operator(false).is_some_and(|n| n.tex.is(Tex::ACCENT))
    }
}
/// What scripts need of their base.
struct Base {
    core: Core,
    /// Size of the core against the element with the scripts.
    scale: f64,
    char: bool,
    ic: f64,
    /// Whether the correction of a slanted base is left out of its width.
    tight: bool,
    above: bool,
    below: bool,
}
impl Base {
    fn new(n: &Node, base: &Boxed) -> Self {
        let mut core = base.core();
        let limits = matches!(n.name, "mover" | "munder" | "munderover");
        let scale = core.scale * base.ratio;
        let char = core.char && scale == 1.;
        let line = |i| limits && n.children.get(i).is_some_and(Node::line_mark);
        let (above, below) = match n.name {
            "mover" => (line(1), false),
            "munder" => (false, line(1)),
            _ => (line(2), line(1)),
        };
        let accent = char && n.children.get(1).is_some_and(Node::accent_mark);
        let lower = !matches!(n.name, "msup" | "mover");
        core.over = core.over.or(Some(false));
        core.under = core.under.or(Some(false));
        Self { ic: core.ic * scale, tight: !above && !below && (lower || accent), core, scale, char, above, below }
    }
    fn zero(&self, v: f64) -> f64 {
        if self.char && !self.core.large { 0. } else { v }
    }
    fn width(&self, base: &Boxed) -> f64 {
        base.width() - if self.tight { self.ic } else { 0. } + 0.033
    }
    fn slant(&self) -> f64 {
        if self.core.ic != 0. { (1.05 * self.core.ic + 0.05) * self.scale } else { 0. }
    }
    fn skew(&self, accent: bool) -> f64 {
        (if accent { self.core.sk } else { 0. } + 0.75 * self.core.ic) * self.scale
    }
    fn up(&self, n: &Node, sup: &Boxed) -> f64 {
        let least = if n.tex.is(Tex::CRAMPED) {
            0.289
        } else if n.tex.is(Tex::DISPLAY) {
            0.413
        } else {
            0.363
        };
        self.zero(self.core.h * self.scale - 0.386 * sup.ratio).max(least).max(sup.depth() + HEIGHT / 4.)
    }
    fn down(&self, sub: &Boxed) -> f64 {
        let low = self.zero(self.core.d * self.scale + 0.05 * sub.ratio);
        low.max(0.15).max(sub.height() - 0.8 * HEIGHT)
    }
    // The first script decides how far the upper one goes up.
    fn both(&self, n: &Node, sub: &Boxed, sup: &Boxed, first: &Boxed) -> (f64, f64) {
        let mut u = self.up(n, first);
        let mut v = self.zero(self.core.d * self.scale + 0.05 * sub.ratio).max(0.247);
        let gap = (u - sup.depth()) - (sub.height() - v);
        if gap < LINE {
            v += LINE - gap;
            let lift = 0.8 * HEIGHT - (u - sup.depth());
            if lift > 0. {
                u += lift;
                v -= lift
            }
        }
        (u, v)
    }
}
fn wide(n: &Node) -> (Option<usize>, Option<usize>) {
    match n.name {
        "msub" | "munder" => (Some(1), None),
        "msup" | "mover" => (None, Some(1)),
        _ => (Some(1), Some(2)),
    }
}

impl Style<'_> {
    pub(super) fn scripts(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let boxes = self.around(n, grow, false)?;
        self.beside(n, boxes)
    }
    // Everything around a base. What grows with a base has been measured
    // before, for its scripts.
    fn around(self, n: &Node, grow: Option<Stretch>, limits: bool) -> Result<Vec<Boxed>> {
        let settle = |g: Stretch| Stretch { settled: true, ..g };
        if limits {
            return self.grown_limits(&n.children, grow.map(settle));
        }
        let kid = |(i, k)| if i == 0 { self.layout(k, grow.map(settle)) } else { self.child(k) };
        n.children.iter().enumerate().map(kid).collect()
    }
    fn beside(self, n: &Node, boxes: Vec<Boxed>) -> Result<Boxed> {
        let mut boxes = boxes.into_iter();
        let base = boxes.next().ok_or(Error::Limit("script parts"))?;
        let b = Base::new(n, &base);
        let (lo, hi) = wide(n);
        let sub = lo.and_then(|_| boxes.next());
        let sup = hi.and_then(|_| boxes.next());
        let x = b.width(&base);
        let mut out = Boxed::empty();
        match (sub, sup) {
            (Some(sub), Some(sup)) => {
                let (u, v) = b.both(n, &sub, &sup, &sub);
                out.append(base);
                let at = x + b.slant();
                self.script(&mut out, sup, at, u);
                self.script(&mut out, sub, x, -v)
            }
            (Some(sub), None) => {
                let v = b.down(&sub);
                out.append(base);
                self.script(&mut out, sub, x, -v)
            }
            (None, Some(sup)) => {
                let u = b.up(n, &sup);
                out.append(base);
                let at = x + b.slant() - if b.tight { 0. } else { b.ic };
                self.script(&mut out, sup, at, u)
            }
            _ => out.append(base),
        }
        out.w += 0.05;
        Ok(out.clean())
    }
    fn script(self, out: &mut Boxed, b: Boxed, x: f64, y: f64) {
        out.cover(&b, x, y);
        out.draw(b, x, y)
    }
    fn grown_limits(self, children: &[Node], grow: Option<Stretch>) -> Result<Vec<Boxed>> {
        // The base grows with the settled measures of its scripts.
        let mut own = self.grown(children, false, None)?;
        if let Some(base) = children.first().filter(|n| n.tex.core != 0) {
            let grows = children.len() > 1 && stretch::reach(base, false).is_some();
            if grow.is_some() || grows {
                let widest = own[1..].iter().map(Boxed::width).fold(0., f64::max);
                let all = children.iter().all(|n| stretch::reach(n, false).is_some());
                let widest = if all { widest.max(own[0].width()) } else { widest };
                let size = [widest / own[0].ratio, 0.];
                let wide = Stretch { vertical: false, size, pair: false, settled: true };
                own[0] = self.layout(base, grow.or(Some(wide)))?
            }
        }
        Ok(own)
    }
    pub(super) fn limits(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let mut boxes = self.around(n, grow, true)?;
        let core = n.children[0].operator(false).unwrap_or(&n.children[0]);
        if !n.tex.is(Tex::DISPLAY) && core.movable_limits() {
            return self.beside(n, boxes);
        }
        let (over, under) = (n.tex.flags & Tex::OVER != 0, n.tex.flags & Tex::UNDER != 0);
        let b = Base::new(n, &boxes[0]);
        let (lo, hi) = wide(n);
        if hi.is_some() && over {
            boxes[0].h = boxes[0].h.max(HEIGHT * boxes[0].scale)
        }
        let base = &boxes[0];
        let double = lo.is_some() && hi.is_some();
        let slant = b.skew(over && hi.is_some());
        let mut shift = [0.; 3];
        if let Some(i) = hi.filter(|_| !b.above) {
            shift[i] = slant
        }
        if let Some(i) = lo.filter(|_| !b.below) {
            shift[i] = -if double { slant } else { b.skew(false) }
        }
        // Everything is centered over the widest part.
        let mut widths: Vec<_> = boxes.iter().map(Boxed::width).collect();
        if b.tight && !b.core.large {
            widths[0] -= b.ic
        }
        let whole = widths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut at: Vec<_> = widths.iter().zip(shift).map(|(w, s)| (whole - w) / 2. + s).collect();
        let first = at.iter().copied().fold(0., f64::min);
        at.iter_mut().for_each(|x| *x -= first);
        let mut y = [0.; 3];
        if let Some(i) = hi {
            let d = boxes[i].depth();
            let far = if b.above { LINE } else { NEAR };
            let gap = if over { far } else { (0.2 - d.max(0.)).max(0.111) };
            y[i] = base.height() + gap - if b.core.over == Some(true) { NEAR } else { 0. } + d
        }
        if let Some(i) = lo {
            let h = boxes[i].height();
            let far = if b.below { LINE } else { NEAR };
            let gap = if under { far } else { (0.6 - h).max(0.167) };
            y[i] = -(base.depth() + gap - if b.core.under == Some(true) { NEAR } else { 0. } + h)
        }
        let mut out = Boxed::empty();
        for ((b, x), y) in boxes.into_iter().zip(at).zip(y) {
            self.script(&mut out, b, x, y)
        }
        out.h += if hi.is_some() { 0.1 } else { 0. };
        out.d += if lo.is_some() { 0.1 } else { 0. };
        let mut core = b.core;
        core.scale = b.scale;
        // Scripts look through accents, and through nothing else.
        let accent = b.char && n.children.get(1).is_some_and(Node::accent_mark);
        if !accent {
            core = Core { over: None, under: None, ..out.core() }
        }
        core.over = Some(over);
        core.under = Some(under);
        out.core = Some(core);
        Ok(out.clean())
    }
    /// Scripts at the four corners of a base.
    pub(super) fn corners(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let base = self.layout(&n.children[0], grow.map(|g| Stretch { settled: true, ..g }))?;
        let rest = &n.children[1..];
        let cut = rest.iter().position(|k| k.name == "mprescripts").unwrap_or(rest.len());
        let row = |kids: &[Node]| -> Result<_> {
            let mut rows = [Boxed::empty(), Boxed::empty()];
            let mut pairs = vec![];
            for pair in kids.chunks(2) {
                let mut two = pair.iter().map(|k| self.child(k)).collect::<Result<Vec<_>>>()?;
                let hi = if two.len() > 1 { two.pop() } else { None };
                let (lo, hi) = (two.pop().unwrap_or_else(Boxed::empty), hi.unwrap_or_else(Boxed::empty));
                let w = lo.width().max(hi.width());
                for (r, b) in rows.iter_mut().zip([&lo, &hi]) {
                    r.w += w;
                    r.h = r.h.max(b.height());
                    r.d = r.d.max(b.depth())
                }
                pairs.push((lo, hi, w))
            }
            Ok((rows, pairs))
        };
        let (after, post) = row(&rest[..cut])?;
        let (before, pre) = row(rest.get(cut + 1..).unwrap_or(&[]))?;
        let join =
            |i: usize| Boxed { h: after[i].h.max(before[i].h), d: after[i].d.max(before[i].d), ..Boxed::empty() };
        let (sub, sup) = (join(0), join(1));
        let b = Base::new(n, &base);
        let none = Boxed::empty().clean();
        let first = post.first().map_or(&none, |p| &p.0);
        let flat = |b: &Boxed| b.h == 0. && b.d == 0.;
        let (u, v) = if flat(&sub) {
            (b.up(n, first), 0.)
        } else if flat(&sup) {
            (-b.down(first), 0.)
        } else {
            b.both(n, &sub, &sup, first)
        };
        let mut out = Boxed::empty();
        let whole = |out: &mut Boxed, rows: &[Boxed; 2], x: f64| {
            out.cover(&rows[1], x, u);
            out.cover(&rows[0], x, -v)
        };
        if !pre.is_empty() {
            whole(&mut out, &before, 0.05)
        }
        let ahead = out.w.max(0.);
        out.w = ahead + base.outer();
        out.h = out.h.max(base.height());
        out.d = out.d.max(base.depth());
        if !post.is_empty() {
            let x = out.w;
            whole(&mut out, &after, x);
            out.w += 0.05
        }
        let left = n.tex.is(Tex::LEFT);
        let draw = |out: &mut Boxed, pairs: Vec<(Boxed, Boxed, f64)>, start: f64, left: bool| {
            let mut rows = [Boxed::empty(), Boxed::empty()];
            let mut x = 0.;
            for (lo, hi, w) in pairs {
                for (r, b) in rows.iter_mut().zip([hi, lo]) {
                    let free = w - b.width();
                    r.draw(b, x + if left { 0. } else { free }, 0.)
                }
                x += w
            }
            let [hi, lo] = rows;
            out.draw(hi, start, u);
            out.draw(lo, start, -v);
            start + x
        };
        let mut x = 0.;
        if !pre.is_empty() {
            x = draw(&mut out, pre, 0.05, left)
        }
        let w = base.w;
        out.draw(base, x, 0.);
        if !post.is_empty() {
            draw(&mut out, post, x + w, true);
        }
        Ok(out.clean())
    }
}
