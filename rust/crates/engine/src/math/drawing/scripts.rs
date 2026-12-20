use super::*;

fn parts(n: &Node) -> (&Node, Option<&Node>, Option<&Node>) {
    let rest = &n.children[1..];
    match n.name() {
        "msub" | "munder" => (&n.children[0], rest.first(), None),
        "msup" | "mover" => (&n.children[0], None, rest.first()),
        _ => (&n.children[0], rest.first(), rest.get(1)),
    }
}

impl Node {
    pub(crate) fn movable_limits(&self) -> bool {
        self.attribute("movablelimits") == Some("true")
            || (self.name == "mo"
                && self.attribute("movablelimits") != Some("false")
                && self.text.chars().next().and_then(|c| font::operator(1, c)).is_some_and(|(_, f)| f & 8 != 0))
    }
}

impl Style {
    pub(super) fn scripts(self, n: &Node) -> Result<Boxed> {
        let (base, lower, upper) = parts(n);
        let base = self.layout(base)?;
        let lo = lower.map(|s| self.child(s, self.script(true))).transpose()?;
        let hi = upper.map(|s| self.child(s, self.script(false))).transpose()?;
        let ratio = self.script(false).size() / self.size();
        let drop = |x: f64| if base.single && !base.large { 0. } else { x };
        let sup = if self.cramped {
            0.289_f64
        } else if self.display {
            0.413
        } else {
            0.363
        };
        let mut u = sup.max(drop(base.h - 0.386 * ratio)).max(hi.as_ref().map_or(0., |b| b.d) + 0.442 / 4.);
        let mut v = drop(base.d + 0.05 * ratio);
        if let Some(sub) = &lo {
            if let Some(top) = &hi {
                v = v.max(0.247);
                let lack = 0.18 - (u - top.d - sub.h + v);
                if lack > 0. {
                    let shift = (0.8 * 0.442 - u + top.d).max(0.);
                    u += shift;
                    v += lack - shift;
                }
            } else {
                v = v.max(0.15).max(sub.h - 0.8 * 0.442);
            }
        }
        let x = base.w - base.ic + 0.033;
        let delta = if base.ic != 0. { 1.05 * base.ic + 0.05 } else { 0. };
        let mut b = Boxed::default();
        b.put(base, 0., 0.);
        if let Some(top) = hi {
            b.put(top, x + delta, u)
        }
        if let Some(bottom) = lo {
            b.put(bottom, x, -v)
        }
        b.w += 0.05;
        Ok(b)
    }
    pub(super) fn limits(self, n: &Node) -> Result<Boxed> {
        let (base, lower, upper) = parts(n);
        if !self.display && base.movable_limits() {
            return self.scripts(n);
        }
        let mut base = self.layout(base)?;
        let mark = |s: &Node| {
            s.name == "mo" && matches!(s.text.as_str(), "→" | "^" | "~" | "¯" | "˙" | "¨" | "˘" | "ˇ" | "―" | "⏞" | "⏟")
        };
        let with_accent = upper.is_some_and(mark);
        let get = |s: &Node, down: bool| {
            if mark(s) {
                if s.attribute("stretchy") != Some("false")
                    && let Some(c) = s.text.chars().next()
                    && let Some(delim) = font::delimiter(c)
                    && !delim.vertical
                {
                    return self.horizontal(delim, base.w, c != '―');
                }
                self.token(s, true)
            } else {
                self.child(s, self.script(down))
            }
        };
        let lo = lower.map(|s| get(s, true)).transpose()?;
        let hi = upper.map(|s| get(s, false)).transpose()?;
        let line = |s: &Node| s.text == "―";
        let remove = with_accent && !base.large && !upper.is_some_and(line);
        let bw = base.w - if remove { base.ic } else { 0. };
        let delta = if with_accent { base.sk } else { 0. } + 0.75 * base.ic;
        let width = bw.max(lo.as_ref().map_or(0., |b| b.w)).max(hi.as_ref().map_or(0., |b| b.w));
        let lx = lo.as_ref().map_or(0., |b| (width - b.w) / 2. - if lower.is_some_and(line) { 0. } else { delta });
        let hx = hi.as_ref().map_or(0., |b| (width - b.w) / 2. + if upper.is_some_and(line) { 0. } else { delta });
        let dx = -lx.min(hx).min(0.);
        let mut b = Boxed::default();
        if with_accent {
            base.h = base.h.max(0.442 * self.size())
        }
        let (h, d) = (base.h, base.d);
        let (below, above) = (base.accent_below, base.accent_above);
        b.accent_below = lower.is_some_and(mark);
        b.accent_above = with_accent;
        if with_accent {
            b.single = base.single;
            b.ic = base.ic;
            b.sk = base.sk;
        }
        b.put(base, dx + (width - bw) / 2., 0.);
        if let Some(bottom) = lo {
            let k = if lower.is_some_and(line) {
                0.18
            } else if lower.is_some_and(mark) {
                0.105
            } else {
                (0.6 - bottom.h).max(0.167)
            };
            let y = -(d + bottom.h + k - if below { 0.105 } else { 0. });
            b.put(bottom, lx + dx, y);
            b.d += 0.1;
        }
        if let Some(top) = hi {
            let k = if upper.is_some_and(line) {
                0.18
            } else if with_accent {
                0.105
            } else {
                (0.2 - top.d.max(0.)).max(0.111)
            };
            let y = h + k + top.d - if above { 0.105 } else { 0. };
            b.put(top, hx + dx, y);
            b.h += 0.1;
        }
        Ok(b)
    }
    pub(super) fn fraction(self, n: &Node) -> Result<Boxed> {
        let next = if self.display { Style { display: false, ..self } } else { self.script(false) };
        let top = self.child(&n.children[0], next)?;
        let bottom = self.child(&n.children[1], Style { cramped: true, ..next })?;
        let w = top.w.max(bottom.w);
        let mut b = Boxed::default();
        let (u, v, margin) = if n.attribute("linethickness") == Some("0") {
            let (u, v, gap) = if self.display { (0.676, 0.686, 0.42) } else { (0.444, 0.345, 0.18) };
            let extra = ((gap + top.d + bottom.h - u - v) / 2.).max(0.);
            (u + extra, v + extra, 0.)
        } else {
            let (u, v, gap) = if self.display { (0.676, 0.686, 0.21) } else { (0.394, 0.345, 0.09) };
            ((top.d + 0.25 + gap).max(u), (bottom.h - 0.25 + gap).max(v), 0.22)
        };
        let tx = (w - top.w) / 2. + margin;
        let bx = (w - bottom.w) / 2. + margin;
        b.put(top, tx, u);
        b.put(bottom, bx, -v);
        b.w = w + margin * 2.;
        if margin > 0.12 {
            b.rule(0.12, 0.22, w + 0.2, 0.06, self.fill);
        }
        Ok(b)
    }
}
