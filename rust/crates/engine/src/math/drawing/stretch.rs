use super::*;
use font::Delimiter;
impl Style {
    fn piece(self, code: u32, v: Variant) -> Result<Boxed> {
        let c = char::from_u32(code).ok_or(Error::Limit("delimiter code"))?;
        let g = self.glyph(v, c)?;
        let [h, d, w, ic, sk] = g.metrics();
        let mut b = Boxed { h, d, ic, sk, ..Boxed::default() };
        self.draw(&mut b, g, v, 0)?;
        b.w = w + ic;
        Ok(b)
    }
    fn sized(self, d: &Delimiter, index: usize) -> Result<Boxed> {
        let code = d.codes.get(index).copied().filter(|k| *k != 0).unwrap_or(d.glyph);
        self.piece(code, Variant::size(d.variants.get(index).copied().unwrap_or(index)))
    }
    pub(super) fn vertical(self, d: &Delimiter, target: f64, exact: bool, symmetric: bool) -> Result<Boxed> {
        let threshold = if exact { target } else { (target * 0.901).max(target - 0.3) };
        let mut b = if let Some(i) = d.sizes.iter().position(|v| *v >= threshold) {
            self.sized(d, i)?
        } else if d.parts.is_empty() {
            self.sized(d, d.sizes.len().saturating_sub(1))?
        } else {
            self.extended(d, target)?
        };
        if symmetric {
            let change = (b.d - b.h) / 2. + 0.25;
            b.h += change;
            b.d -= change;
            for g in &mut b.ink {
                g.origin.y += pos(change)
            }
        }
        Ok(b)
    }
    fn part(self, d: &Delimiter, index: usize) -> Result<Option<Boxed>> {
        d.parts.get(index).copied().filter(|c| *c != 0).map(|c| self.piece(c, Variant::size(4))).transpose()
    }
    // Extenders deliberately overlap the end pieces by 0.1em. The
    // reference contours expose the inside of a nested SVG viewport.
    fn extended(self, d: &Delimiter, height: f64) -> Result<Boxed> {
        let mut total = height.max(d.min);
        if let [step, ends] = d.full {
            total = ends + step * ((total - ends).max(0.) / step).ceil();
        }
        let (h, depth, w) = (total / 2. + 0.25, total / 2. - 0.25, d.dims[2]);
        let mut out = Boxed { h, d: depth, w, ..Boxed::default() };
        let mut cap = |index, anchor: f64| -> Result<f64> {
            let Some(p) = self.part(d, index)? else { return Ok(0.) };
            let x = (w - p.w + p.ic) / 2.;
            let y = if index == 0 { anchor - p.h } else { p.d - anchor };
            let size = p.h + p.d;
            out.put(p, x, y);
            Ok(size)
        };
        let t = cap(0, h)?;
        let b = cap(2, depth)?;
        let stroke = |out: &mut Boxed, above: f64, below: f64, top: f64, bottom: f64| -> Result<()> {
            let Some(mut p) = self.part(d, 1)? else { return Ok(()) };
            let bottom = (bottom - 0.1).max(0.);
            let extent = above + below - (top - 0.1).max(0.) - bottom;
            if extent <= 0. || p.h + p.d <= 0. {
                return Ok(());
            }
            let scale = 1.5 * extent / (p.h + p.d);
            let low = (scale * (p.h - p.d) - extent) / 2.;
            let x = pos((w - p.w + p.ic) / 2.);
            let y = pos(bottom - below) - pos(low);
            p.scale_ink(1., fixed(scale, 1000.));
            for i in &mut p.ink {
                i.origin = i.origin + Point::new(x, y);
            }
            out.ink.extend(p.ink);
            Ok(())
        };
        if let Some(mid) = self.part(d, 3)? {
            let x = (w - mid.w + mid.ic) / 2.;
            let y = (mid.d - mid.h) / 2. + 0.25;
            let (top, bottom) = (mid.h + y, mid.d - y);
            out.put(mid, x, y);
            stroke(&mut out, h, 0., t, top)?;
            stroke(&mut out, 0., depth, bottom, b)?;
        } else {
            stroke(&mut out, h, depth, t, b)?;
        }
        out.w = w;
        out.h = h;
        out.d = depth;
        Ok(out)
    }
    pub(super) fn horizontal(self, d: &Delimiter, width: f64, accent: bool) -> Result<Boxed> {
        let width = width.max(d.min);
        let target = if accent { (width / 0.901).min(width + 0.3) } else { (width * 0.901).max(width - 0.3) };
        if let Some(i) = d.sizes.iter().position(|v| *v >= target) {
            let mut b = self.sized(d, i.saturating_sub(usize::from(accent)))?;
            if accent {
                for g in &mut b.ink {
                    g.origin.x -= pos(b.w / 2.)
                }
                b.w = 0.;
            }
            return Ok(b);
        }
        if d.parts.is_empty() {
            return self.sized(d, d.sizes.len().saturating_sub(1));
        }
        let mut out = Boxed::default();
        let mut left = 0.;
        let mut right = 0.;
        if let Some(p) = self.part(d, 0)? {
            left = p.w - p.ic;
            out.put(p, 0., 0.);
        }
        if let Some(p) = self.part(d, 2)? {
            right = p.w - p.ic;
            out.put(p, width - right, 0.);
        }
        let stroke = |out: &mut Boxed, at: f64, total: f64, l: f64, r: f64| -> Result<()> {
            let Some(mut p) = self.part(d, 1)? else { return Ok(()) };
            let left = (l - 0.1).max(0.);
            let span = total - left - (r - 0.1).max(0.);
            if span <= 0. || p.w <= p.ic {
                return Ok(());
            }
            let scale = 1.5 * (span / (p.w - p.ic));
            let x = pos(at + left) - pos((scale * (p.w - p.ic) - span) / 2.);
            p.scale_ink(fixed(scale, 1000.), 1.);
            for i in &mut p.ink {
                i.origin.x += x;
            }
            out.ink.extend(p.ink);
            Ok(())
        };
        if let Some(mid) = self.part(d, 3)? {
            let half = (mid.w - mid.ic) / 2.;
            out.put(mid, width / 2. - half, 0.);
            stroke(&mut out, 0., width / 2., left, half)?;
            stroke(&mut out, width / 2., width / 2., half, right)?;
        } else {
            stroke(&mut out, 0., width, left, right)?;
        }
        out.h = d.dims[0];
        out.d = d.dims[1];
        out.w = width;
        Ok(out)
    }
    pub(super) fn fences(self, nodes: &[Node], boxes: &mut [Boxed]) -> Result<()> {
        fn stretch(n: &Node) -> Option<&'static Delimiter> {
            if n.name != "mo" || n.attribute("stretchy") == Some("false") {
                return None;
            }
            let c = n.text.chars().next()?;
            if !matches!(n.attribute("stretchy"), Some("true"))
                && n.attribute("minsize").is_none()
                && !(0..3).find_map(|i| font::operator(i, c)).is_some_and(|(_, flags)| flags & 2 != 0)
            {
                return None;
            }
            font::delimiter(c).filter(|d| d.vertical)
        }
        if !nodes.iter().any(|n| stretch(n).is_some()) {
            return Ok(());
        }
        let mut h = 0_f64;
        let mut d = 0_f64;
        for (n, b) in nodes.iter().zip(boxes.iter()) {
            if stretch(n).is_none() {
                h = h.max(b.h);
                d = d.max(b.d)
            }
        }
        for (n, b) in nodes.iter().zip(boxes) {
            let Some(data) = stretch(n) else { continue };
            let symmetric = n.attribute("symmetric") != Some("false");
            let target = if symmetric { 2. * (h - 0.25).max(d + 0.25) } else { h + d };
            let exact = n.attribute("minsize").is_some();
            *b = self.vertical(data, length(n, "minsize", target)?, exact, symmetric)?;
        }
        Ok(())
    }
    pub(super) fn sqrt(self, n: &Node) -> Result<Boxed> {
        let next = Style { cramped: true, ..self };
        let (body, index) = if n.name == "mroot" {
            (next.layout(&n.children[0])?, Some(self.child(&n.children[1], self.script(false).script(false))?))
        } else {
            (next.row(&n.children)?, None)
        };
        let p = if self.display { 0.442 } else { 0.06 };
        let target = body.h + body.d + 0.12 + p / 4.;
        let surd = self.vertical(font::delimiter('√').unwrap(), target, true, false)?;
        let total = surd.h + surd.d;
        let q = if total > target { (total - (target - 0.12 - p / 2.)) / 2. } else { 0.06 + p / 4. };
        let h = body.h + q + 0.06;
        let mut b = Boxed { h: h + 0.06, ..Boxed::default() };
        let extended = target > 3.;
        let offset = if extended { 0.5 } else { 0.6 } * surd.w;
        let dx = index.as_ref().map_or(0., |r| (r.w - offset).max(0.));
        let x = dx + surd.w;
        let y = h - surd.h;
        let width = body.w;
        b.put(body, x, 0.);
        if let Some(r) = index {
            let rx = (offset - r.w).max(0.);
            let ry = if extended { 1.9 } else { 0.55 * total } - (total - h) + r.d.max(0.);
            b.put(r, rx, ry);
        }
        let t = 0.06 * self.size();
        let metrics = (b.h.max(y + surd.h), b.d.max(surd.d - y));
        b.put(surd, dx, y + t - 0.06);
        (b.h, b.d) = metrics;
        b.rule(x, h - 0.06, width, t, self.fill);
        Ok(b)
    }
}
