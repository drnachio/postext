use super::*;
use crate::math::Fence;

// TeX atom classes. A negative space remains active in script styles.
const ORD: i8 = 0;
const OP: i8 = 1;
const BIN: i8 = 2;
const REL: i8 = 3;
const OPEN: i8 = 4;
const CLOSE: i8 = 5;
const PUNCT: i8 = 6;
const INNER: i8 = 7;
const SPACE: i8 = -1;
fn glue(a: i8, b: i8, script: bool) -> f64 {
    let units = match (a, b) {
        (ORD | OP | CLOSE | INNER, OP) | (OP, ORD) => -3,
        (BIN, ORD | OP | OPEN | INNER) | (ORD | CLOSE | INNER, BIN) => 4,
        (REL, ORD | OP | OPEN | INNER) | (ORD | OP | CLOSE | INNER, REL) => 5,
        (ORD | OP | CLOSE, INNER)
        | (PUNCT, ORD | OP | REL | OPEN | CLOSE | PUNCT | INNER)
        | (INNER, ORD | OPEN | PUNCT | INNER) => 3,
        _ => 0i8,
    };
    if script && units > 0 { 0. } else { units.abs() as f64 / 18. }
}
fn operator(n: &Node) -> (i8, u8) {
    let Some(c) = n.text.chars().next() else { return (ORD, 0) };
    for form in 0..3 {
        if let Some(data) = font::operator(form, c) {
            return data;
        }
    }
    (ORD, 0)
}
fn class(n: &Node) -> i8 {
    match n.fence {
        Fence::Open | Fence::Left => return OPEN,
        Fence::Close | Fence::Right => return CLOSE,
        _ => {}
    }
    match n.name() {
        "mo" if n.attribute("movablelimits") == Some("true") => OP,
        "mo" => match n.attribute("fence") {
            Some("true") => match n.text.as_str() {
                "(" | "[" | "{" | "⌈" | "⌊" | "⟨" => OPEN,
                ")" | "]" | "}" | "⌉" | "⌋" | "⟩" => CLOSE,
                _ => ORD,
            },
            _ => operator(n).0,
        },
        "mrow" | "mstyle" if n.operator => OP,
        "mi" if n.operator || super::super::symbols::function(&n.text) => OP,
        "mspace" => SPACE,
        "mrow"
            if n.children.len() == 1
                && n.children[0].name == "mo"
                && (n.children[0].attribute("minsize").is_some() || n.children[0].text == "⟶") =>
        {
            class(&n.children[0])
        }
        "mstyle" if n.children.len() == 1 => class(&n.children[0]),
        "mrow"
            if n.children.len() > 1
                && n.children.first().is_some_and(|c| {
                    c.name == "mo"
                        && c.attribute("stretchy") != Some("false")
                        && (c.attribute("fence") == Some("true") || operator(c).0 == OPEN)
                }) =>
        {
            INNER
        }
        "msub" | "msup" | "msubsup" | "munderover" | "mover" | "munder" => {
            match n.children.first().map_or(ORD, class) {
                INNER => ORD,
                c => c,
            }
        }
        _ => ORD,
    }
}
impl Style {
    pub(super) fn row(self, children: &[Node]) -> Result<Boxed> {
        self.row_start(children, false)
    }
    pub(super) fn row_start(self, children: &[Node], aligned: bool) -> Result<Boxed> {
        if let [only] = children
            && !aligned
        {
            return self.layout(only);
        }
        let mut classes = Vec::with_capacity(children.len());
        let mut prev = None;
        for (i, n) in children.iter().enumerate() {
            let mut k = class(n);
            if k != SPACE {
                if let Some(j) = prev {
                    let a = classes[j];
                    if a == BIN && matches!(k, REL | CLOSE | PUNCT) {
                        classes[j] = ORD;
                    }
                    if k == BIN && matches!(a, OP | BIN | REL | OPEN | PUNCT) {
                        k = ORD;
                    }
                } else if k == BIN && !aligned {
                    k = ORD;
                }
                prev = Some(i);
            }
            classes.push(k);
        }
        if let Some(j) = prev
            && classes[j] == BIN
        {
            classes[j] = ORD;
        }
        let mut boxes = children.iter().map(|n| self.layout(n)).collect::<Result<Vec<_>>>()?;
        self.fences(children, &mut boxes)?;
        let mut out = Boxed::default();
        let mut prev = if aligned { ORD } else { SPACE };
        let mut fraction = false;
        let mut x = 0.;
        let mut h = f64::NEG_INFINITY;
        let mut d = h;
        for ((b, k), n) in boxes.into_iter().zip(classes).zip(children) {
            let mut left = 0.;
            if k != SPACE {
                // A fraction has no explicit atom class. A following operator
                // resolves it to ORD, other atoms see no previous class.
                if !fraction || n.name == "mo" {
                    left = glue(prev, k, self.level > 0);
                }
                fraction = n.name == "mfrac";
                prev = if k == INNER && n.name == "mrow" { CLOSE } else { k };
            }
            let w = b.w;
            h = h.max(b.h);
            d = d.max(b.d);
            out.put(b, x + left, 0.);
            // Accumulate the complete advance of each atom exactly once.
            x += left + w;
        }
        out.w = x;
        if !children.is_empty() {
            out.h = h;
            out.d = d;
        }
        Ok(out)
    }
    pub(super) fn token(self, n: &Node, accent: bool) -> Result<Boxed> {
        let single = n.text.chars().count() == 1;
        let mut variant =
            self.variant.unwrap_or(if n.name == "mi" && single { Variant::ITALIC } else { Variant::NORMAL });
        let flags = if n.name == "mo" { operator(n).1 } else { 0 };
        if n.attribute("minsize").is_some()
            && let Some(delim) = n.text.chars().next().and_then(font::delimiter)
            && delim.vertical
        {
            return self.vertical(delim, length(n, "minsize", 0.)?, true, true);
        }
        if n.name == "mo" && n.text == "⇌" {
            variant = Variant::size(5);
        }
        let large = flags & 1 != 0;
        if large {
            variant = Variant::size(if self.display { 2 } else { 1 })
        }
        let mut t = Boxed { single: single && n.name != "mtext", large, ..Boxed::default() };
        if !n.text.is_empty() {
            t.h = f64::NEG_INFINITY;
            t.d = f64::NEG_INFINITY;
        }
        for c in n.text.chars() {
            let c = match c {
                '\u{a0}' => ' ',
                '-' if matches!(n.name, "mo" | "mn") => '−',
                '→' if accent => '⃗',
                _ => c,
            };
            let Some(g) = variant.get(c) else {
                let wide = matches!(c as u32,0x1100..=0x115f|0x2329|0x232a|0x2e80..=0x303e|0x3040..=0x3247|
                    0x3250..=0x4dbf|0x4e00..=0xa4c6|0xa960..=0xa97c|0xac00..=0xd7a3|0xf900..=0xfaff|
                    0xfe10..=0xfe19|0xfe30..=0xfe6b|0xff01..=0xff60|0xffe0..=0xffe6|0x1b000..=0x1b001|
                    0x1f200..=0x1f251|0x20000..=0x3fffd);
                t.ink.push(Ink {
                    shape: Shape::Text(c, variant),
                    origin: Point::new(pos(t.w), 0.),
                    factor: Point::new(1., 1.),
                    fill: self.fill,
                });
                t.w += if wide { 1. } else { 0.6 };
                t.h = t.h.max(0.75);
                t.d = t.d.max(0.2);
                t.ic = 0.;
                t.sk = 0.;
                continue;
            };
            let [h, d, w, ic, sk] = g.metrics();
            t.h = t.h.max(h);
            t.d = t.d.max(d);
            self.draw(&mut t, g, variant, 0)?;
            t.w += w;
            t.ic = ic;
            t.sk = if single { sk } else { 0. };
        }
        if matches!(n.name, "mi" | "mo") {
            t.w += t.ic;
        }
        if n.attribute("symmetric") == Some("true") || flags & 4 != 0 && n.attribute("symmetric") != Some("false") {
            let delta = (t.d - t.h) * 0.5 + 0.25;
            t.h += delta;
            t.d -= delta;
            for g in &mut t.ink {
                g.origin.y += pos(delta)
            }
        }
        if accent {
            for g in &mut t.ink {
                g.origin.x += pos(-t.w / 2.)
            }
            t.w = 0.;
        }
        Ok(t)
    }
    pub(super) fn glyph(self, v: Variant, c: char) -> Result<Glyph> {
        v.get(c).ok_or_else(|| Error::Unsupported(format!("math glyph U+{:04X} in variant {}", c as u32, v.0)))
    }
    pub(super) fn draw(self, t: &mut Boxed, g: Glyph, variant: Variant, depth: usize) -> Result<()> {
        if depth > 4 {
            return Err(Error::Limit("formula glyph substitution"));
        }
        if let Some(alias) = g.alias() {
            let x = t.w;
            for c in alias.chars() {
                let part = self.glyph(variant, c)?;
                self.draw(t, part, variant, depth + 1)?;
                t.w += part.metrics()[2];
            }
            t.w = x;
        } else if g.outline().next().is_some() {
            t.ink.push(Ink {
                shape: Shape::Outline(g),
                origin: Point::new(pos(t.w), 0.),
                factor: Point::new(1., 1.),
                fill: self.fill,
            });
        }
        Ok(())
    }
}

// Keep the operator table and its fallback rules in one place. The
// publication writer uses the same classes to delimit argument groups.
#[cfg(feature = "publication")]
impl Node {
    pub(crate) fn operator_name(&self) -> bool {
        matches!(self.name(), "mo" | "mi") && class(self) == OP
    }
    pub(crate) fn separates_terms(&self) -> bool {
        self.name() == "mo" && matches!(class(self), BIN | REL | PUNCT)
    }
    pub(crate) fn fence_depth(&self) -> i8 {
        if self.name() != "mo" {
            return 0;
        }
        match class(self) {
            OPEN => 1,
            CLOSE => -1,
            _ => 0,
        }
    }
}
