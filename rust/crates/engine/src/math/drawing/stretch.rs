//! Delimiters and arrows that grow with what is next to them.
use super::*;
use font::Delimiter;

/// Most of a size has to be covered, or all but this part.
const SHARE: f64 = 0.901;
const SHORT: f64 = 0.3;
/// Pieces lie over each other by this much.
const LAP: f64 = 0.1;

/// The sign an element grows by, in one direction.
pub(super) fn reach(n: &Node, vertical: bool) -> Option<&Node> {
    let op = n.operator(true).filter(|op| op.tex.flags & 2 != 0)?;
    let mut chars = op.text.chars();
    let c = chars.next().filter(|_| chars.next().is_none());
    atoms::sign(c, vertical).map(|_| op)
}

impl Style<'_> {
    fn piece(self, code: u32, v: Variant) -> Result<Boxed> {
        let c = char::from_u32(code).ok_or(Error::Limit("delimiter code"))?;
        let g = self.glyph(v, c)?;
        let [h, d, w, ic, sk] = g.metrics();
        let mut b = Boxed { h, d, ic, sk, ..Boxed::empty() };
        self.draw(&mut b, g, v, 0)?;
        b.w = w + ic;
        Ok(b)
    }
    fn sized(self, d: &Delimiter, index: usize) -> Result<Boxed> {
        let code = d.codes.get(index).copied().filter(|k| *k != 0).unwrap_or(d.glyph);
        self.piece(code, Variant::size(d.variants.get(index).copied().unwrap_or(index)))
    }
    fn part(self, d: &Delimiter, index: usize) -> Result<Option<Boxed>> {
        let code = d.parts.get(index).copied().filter(|c| *c != 0);
        let Some(mut b) = code.map(|c| self.piece(c, Variant::size(4))).transpose()? else { return Ok(None) };
        b.w -= b.ic;
        Ok(Some(b))
    }
    /// Lay out elements of which some grow to the size of the others.
    pub(super) fn grown(self, children: &[Node], vertical: bool, grow: Option<Stretch>) -> Result<Vec<Boxed>> {
        let mut signs = 0;
        if children.len() > 1 {
            signs = children.iter().filter(|n| reach(n, vertical).is_some()).count()
        }
        // All of them grow to the tallest. They have to be measured first.
        let all = signs > 1 && signs == children.len();
        let mut size = [0_f64; 2];
        let mut boxes: Vec<Option<Boxed>> = Vec::with_capacity(children.len());
        for n in children {
            let grows = signs > 0 && reach(n, vertical).is_some();
            if grows && !all {
                boxes.push(None);
                continue;
            }
            // An element built on a sign passes on what its parent asks.
            let b = self.layout(n, grow.filter(|_| n.tex.core != 0))?;
            let of = if vertical { [b.height(), b.depth()] } else { [b.width(), 0.] };
            size = [size[0].max(of[0]), size[1].max(of[1])];
            boxes.push(if grows { None } else { Some(b) })
        }
        let mut out = Vec::with_capacity(children.len());
        for (n, b) in children.iter().zip(boxes) {
            out.push(match b {
                Some(b) => b,
                None => {
                    let ratio = if vertical { 1. } else { self.part_of(n) };
                    let own = Stretch { vertical, size: [size[0] / ratio, size[1]], pair: vertical, settled: all };
                    let last = grow.map(|g| Stretch { settled: g.settled || all, ..g });
                    self.layout(n, last.or(Some(own)))?
                }
            })
        }
        Ok(out)
    }
    /// Size of an element against this one.
    fn part_of(self, n: &Node) -> f64 {
        let asked = n.attribute("mathsize").filter(|_| n.name == "mstyle" || n.name == "mo");
        let asked = asked.map_or(self.asked, |v| length(v, 1., 1., self.em));
        Self { asked, ..self }.size(n.tex.level) / self.scale
    }
    pub(super) fn stretched(self, n: &Node, d: &'static Delimiter, g: Stretch) -> Result<Boxed> {
        let symmetric = n.tex.flags & 4 != 0;
        let accent = n.tex.is(Tex::ACCENT);
        let [h, depth] = g.size;
        let whole = match g.pair {
            true if symmetric => 2. * (h - 0.25).max(depth + 0.25),
            true => h + depth,
            false => h,
        };
        let limit = |key, usual| n.attribute(key).map_or(usual, |v| length(v, 1., 1., self.em));
        let (min, max) = (limit("minsize", 0.), limit("maxsize", 1e6));
        let whole = whole.min(max).max(min);
        let wanted = if min != 0. {
            whole
        } else if accent {
            (whole / SHARE).min(whole + SHORT)
        } else {
            (whole * SHARE).max(whole - SHORT)
        };
        let pair = g.pair.then_some(g.size);
        let mut b = self.extent(d, wanted, whole, pair, symmetric, accent)?;
        if b.built {
            return Ok(b);
        }
        if g.vertical && symmetric {
            let up = (b.d - b.h) / 2. + 0.25;
            b.h += up;
            b.d -= up;
            b.transform(Point::new(0., pos(up)), 1.)
        }
        if accent {
            b.transform(Point::new(pos(-b.w / 2.), 0.), 1.);
            b.w = 0.
        }
        b.core = Some(Core { char: true, large: n.tex.flags & 1 != 0, ..b.core() });
        Ok(b)
    }
    /// The first size that is enough, or the sign built out of pieces.
    pub(super) fn extent(
        self,
        d: &Delimiter,
        wanted: f64,
        whole: f64,
        pair: Option<[f64; 2]>,
        symmetric: bool,
        accent: bool,
    ) -> Result<Boxed> {
        if let Some(i) = d.sizes.iter().position(|v| *v >= wanted) {
            return self.sized(d, i.saturating_sub(usize::from(accent)));
        }
        if d.parts.is_empty() {
            return self.sized(d, d.sizes.len().saturating_sub(1));
        }
        let mut total = whole;
        if let [step, ends] = d.full {
            total = ends + step * ((total - ends).max(0.) / step).ceil();
        }
        total = total.max(d.min);
        let mut b = if d.vertical { self.upright(d, total, pair, symmetric)? } else { self.across(d, total)? };
        b.built = true;
        Ok(b)
    }
    // Extenders deliberately overlap the end pieces by 0.1em. The
    // reference contours expose the inside of a nested SVG viewport.
    fn upright(self, d: &Delimiter, total: f64, pair: Option<[f64; 2]>, symmetric: bool) -> Result<Boxed> {
        let pair = pair.filter(|p| p[0] + p[1] == total);
        let [up, down] = pair.unwrap_or([total, 0.]);
        let mut size = up + down;
        let depth = match pair {
            _ if symmetric => {
                if pair.is_some() {
                    size = 2. * (up - 0.25).max(down + 0.25)
                }
                size / 2. - 0.25
            }
            Some(_) => down,
            None => d.dims[1] * (size / (d.dims[0] + d.dims[1])),
        };
        let (h, w) = (size - depth, d.dims[2]);
        let mut out = Boxed::empty();
        let mut cap = |index, anchor: f64| -> Result<f64> {
            let Some(p) = self.part(d, index)? else { return Ok(0.) };
            let y = if index == 0 { anchor - p.h } else { p.d - anchor };
            let size = p.h + p.d;
            let x = (w - p.w) / 2.;
            out.draw(p, x, y);
            Ok(size)
        };
        let t = cap(0, h)?;
        let b = cap(2, depth)?;
        let stroke = |out: &mut Boxed, above: f64, below: f64, top: f64, bottom: f64| -> Result<()> {
            let Some(mut p) = self.part(d, 1)? else { return Ok(()) };
            let bottom = (bottom - LAP).max(0.);
            let extent = above + below - (top - LAP).max(0.) - bottom;
            if extent <= 0. || p.h + p.d <= 0. {
                return Ok(());
            }
            let scale = 1.5 * extent / (p.h + p.d);
            let low = (scale * (p.h - p.d) - extent) / 2.;
            let x = pos((w - p.w) / 2.);
            let y = pos(bottom - below) - pos(low);
            p.scale_ink(1., fixed(scale, 1000.));
            for i in &mut p.ink {
                i.origin = i.origin + Point::new(x, y);
            }
            out.ink.extend(p.ink);
            Ok(())
        };
        if let Some(mid) = self.part(d, 3)? {
            let y = (mid.d - mid.h) / 2. + 0.25;
            let (top, bottom) = (mid.h + y, mid.d - y);
            let x = (w - mid.w) / 2.;
            out.draw(mid, x, y);
            stroke(&mut out, h, 0., t, top)?;
            stroke(&mut out, 0., depth, bottom, b)?;
        } else {
            stroke(&mut out, h, depth, t, b)?;
        }
        (out.w, out.h, out.d) = (w, h, depth);
        Ok(out)
    }
    fn across(self, d: &Delimiter, width: f64) -> Result<Boxed> {
        let mut out = Boxed::empty();
        let mut left = 0.;
        let mut right = 0.;
        if let Some(p) = self.part(d, 0)? {
            left = p.w;
            out.draw(p, 0., 0.);
        }
        if let Some(p) = self.part(d, 2)? {
            right = p.w;
            out.draw(p, width - right, 0.);
        }
        let stroke = |out: &mut Boxed, at: f64, total: f64, l: f64, r: f64| -> Result<()> {
            let Some(mut p) = self.part(d, 1)? else { return Ok(()) };
            let left = (l - LAP).max(0.);
            let span = total - left - (r - LAP).max(0.);
            if span <= 0. || p.w <= 0. {
                return Ok(());
            }
            let scale = 1.5 * (span / p.w);
            let x = pos(at + left) - pos((scale * p.w - span) / 2.);
            p.scale_ink(fixed(scale, 1000.), 1.);
            for i in &mut p.ink {
                i.origin.x += x;
            }
            out.ink.extend(p.ink);
            Ok(())
        };
        if let Some(mid) = self.part(d, 3)? {
            let half = mid.w / 2.;
            out.draw(mid, width / 2. - half, 0.);
            stroke(&mut out, 0., width / 2., left, half)?;
            stroke(&mut out, width / 2., width / 2., half, right)?;
        } else {
            stroke(&mut out, 0., width, left, right)?;
        }
        (out.w, out.h, out.d) = (width, d.dims[0], d.dims[1]);
        Ok(out)
    }
}
