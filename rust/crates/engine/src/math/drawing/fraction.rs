//! Fractions and roots.
use super::*;

/// Half the width of the rule a fraction reaches over its parts.
const EDGE: f64 = 0.1;

fn beside(align: Option<&str>, whole: f64, b: &Boxed) -> f64 {
    match align {
        Some("left") => b.l * b.ratio,
        Some("right") => whole - (b.w + b.r) * b.ratio,
        _ => (whole - b.width()) / 2.,
    }
}
impl Style<'_> {
    pub(super) fn fraction(self, n: &Node) -> Result<Boxed> {
        let [top, bottom] = &n.children[..] else { return Err(Error::Limit("fraction parts")) };
        let (top, bottom) = (self.child(top)?, self.child(bottom)?);
        let display = n.tex.is(Tex::DISPLAY) && n.tex.level == 0;
        let w = top.outer().max(bottom.outer());
        let pad = if n.tex.is(Tex::DELIMITED) { 0. } else { 0.12 };
        let mut b = Boxed::empty();
        if n.attribute("bevelled") == Some("true") {
            return self.bevelled(top, bottom, display);
        }
        let t = n.attribute("linethickness").map_or(0.06, |v| self.length(v, 0.06));
        let (u, v, edge) = if t == 0. {
            let (u, v, gap) = if display { (0.676, 0.686, 0.42) } else { (0.444, 0.345, 0.18) };
            let extra = ((gap + top.d * top.scale + bottom.h * bottom.scale - u - v) / 2.).max(0.);
            (u + extra, v + extra, 0.)
        } else {
            let (u, v, gap) = if display { (0.676, 0.686, 3.5 * t) } else { (0.394, 0.345, 1.5 * t) };
            let up = 0.25 + gap + top.depth().max(u - 0.25 - gap);
            let down = 0.25 - gap - bottom.height().max(v + 0.25 - gap);
            (up, -down, EDGE)
        };
        let tx = beside(n.attribute("numalign"), w, &top) + edge + pad;
        let bx = beside(n.attribute("denomalign"), w, &bottom) + edge + pad;
        b.cover(&top, 0., u);
        b.cover(&bottom, 0., -v);
        b.w += 2. * (pad + edge);
        b.draw(top, tx, u);
        b.draw(bottom, bx, -v);
        if edge > 0. {
            b.rule(pad, 0.25 - t / 2., w + 2. * EDGE, t, self.fill);
        }
        Ok(b.clean())
    }
    fn bevelled(self, top: Boxed, bottom: Boxed, display: bool) -> Result<Boxed> {
        let gap = if display { 0.4 } else { 0.15 };
        let size = |b: &Boxed| b.scale * (b.h + b.d);
        let whole = size(&top).max(size(&bottom)) + 2. * gap;
        let up = top.scale * (top.d - top.h) / 2. + 0.25 + gap;
        let down = bottom.scale * (bottom.d - bottom.h) / 2. + 0.25 - gap;
        let slash = font::delimiter('/').ok_or(Error::Limit("delimiter code"))?;
        let mut bar = self.extent(slash, whole, whole, None, true, false)?;
        let shift = (bar.d - bar.h) / 2. + 0.25;
        bar.transform(Point::new(0., pos(shift)), 1.);
        bar.h += shift;
        bar.d -= shift;
        let (w, wide) = (top.outer(), bar.w);
        let mut b = Boxed::empty();
        b.cover(&top, 0., up);
        let x = top.l * top.ratio;
        b.draw(top, x, up);
        let at = b.w - gap / 2.;
        b.cover(&bar, at, 0.);
        b.draw(bar, w - gap / 2., 0.);
        let at = b.w - gap / 2.;
        b.cover(&bottom, at, down);
        let x = w + wide + bottom.l * bottom.ratio - gap;
        b.draw(bottom, x, down);
        Ok(b.clean())
    }
    pub(super) fn root(self, n: &Node) -> Result<Boxed> {
        if n.name == "mroot"
            && let [body, index] = &n.children[..]
        {
            let (body, index) = (self.child(body)?, self.child(index)?);
            return self.radical(body, Some(index), n.tex.is(Tex::DISPLAY));
        }
        self.radical(self.row(&n.children, None)?, None, n.tex.is(Tex::DISPLAY))
    }
    pub(super) fn radical(self, body: Boxed, index: Option<Boxed>, display: bool) -> Result<Boxed> {
        let p = if display { 0.442 } else { 0.06 };
        let wanted = body.h + body.d + 0.12 + p / 4.;
        let data = font::delimiter('√').ok_or(Error::Limit("delimiter code"))?;
        let surd = self.extent(data, wanted, wanted, Some([wanted - body.d, body.d]), false, false)?;
        let total = surd.h + surd.d;
        let q = if total > wanted { (total - (wanted - 0.12 - p / 2.)) / 2. } else { 0.06 + p / 4. };
        let (top, thick) = (body.h + q + 0.06, 0.06 * self.scale);
        let mut b = Boxed { h: top + 0.06, ..Boxed::empty() };
        let (mut dx, mut place) = (0., None);
        if let Some(r) = index {
            let offset = if surd.built { 0.5 } else { 0.6 } * surd.w;
            let w = r.w.max(offset / r.ratio);
            let y = if surd.built { 1.9 } else { 0.55 * total } - (total - top) + r.depth().max(0.);
            dx = w * r.ratio - offset;
            b.cover(&r, 0., y);
            place = Some(((w - r.w).max(0.) * r.ratio, y, r));
        }
        let (w, line) = (surd.w, body.width());
        b.cover(&surd, dx, top - surd.h);
        b.cover(&body, dx + w, 0.);
        b.draw(body, dx + w, 0.);
        let high = top - 0.06 + thick;
        // The index stays with the sign, which is lower in a small size.
        if let Some((x, y, r)) = place {
            b.draw(r, x, y + high - top)
        }
        let y = high - surd.h;
        b.draw(surd, dx, y);
        b.rule(dx + w, high - thick, line, thick, self.fill);
        Ok(b.clean())
    }
}
