use super::*;

// TeX atom classes. A negative space remains active in script styles.
const ORD: i8 = 0;
const OP: i8 = 1;
const BIN: i8 = 2;
const REL: i8 = 3;
const OPEN: i8 = 4;
const CLOSE: i8 = 5;
const PUNCT: i8 = 6;
const INNER: i8 = 7;
const VCENTER: i8 = 8;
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
/// The spaces a MathML operator has when only one of them is given.
fn usual(op: &Node) -> [f64; 2] {
    let script = op.tex.level > 0;
    let units = match op.tex.class {
        // The relations with spaces of their own.
        REL if op.text == ":" => [2., 3.],
        REL if matches!(&*op.text, "⌢" | "⌣" | "\u{338}") => [5., 5.],
        OP => [2., 3.],
        BIN => [5., 5.],
        REL => [6., 6.],
        PUNCT => [1., 4.],
        _ => [1., 1.],
    };
    units.map(|u| match u / 18. {
        v if !script => v,
        v if v < 2. / 18. => 0.,
        _ => 2. / 18.,
    })
}
impl Node {
    /// The operator this element is built on. Fractions never grow.
    pub(super) fn operator(&self, grows: bool) -> Option<&Self> {
        let mut n = self;
        while n.name != "mo" {
            if n.tex.core == 0 || grows && n.name == "mfrac" {
                return None;
            }
            n = n.children.get(n.tex.core as usize - 1)?
        }
        Some(n)
    }
    fn spaced(&self) -> Option<&Self> {
        let set = |n: &&Self| n.tex.is(Tex::FLAT) || n.attribute("lspace").is_some() || n.attribute("rspace").is_some();
        self.operator(false).filter(set)
    }
}
impl Style<'_> {
    pub(super) fn space(self, n: &Node, b: &mut Boxed) {
        let atom = |c: i8| if c == VCENTER { ORD } else { c };
        // Measuring a table forgets the space before it, also in 1.x.
        if n.name != "mtable" && n.tex.prev >= 0 && n.tex.class >= 0 && n.spaced().is_none() {
            b.l = glue(atom(n.tex.prev), atom(n.tex.class), n.tex.is(Tex::SCRIPT))
        }
    }
    /// Elements one after the other. Delimiters grow to the others.
    pub(super) fn row(self, children: &[Node], grow: Option<Stretch>) -> Result<Boxed> {
        let mut boxes = self.grown(children, true, grow)?;
        let mut out = Boxed::empty();
        if let ([_], [only]) = (children, &boxes[..]) {
            let mut core = only.core();
            core.scale *= only.ratio;
            // A sign that could grow counts as a box, not as a letter.
            core.char &= stretch::reach(&children[0], true).is_none();
            out.core = Some(core)
        }
        if children.len() > 1 {
            let mut before = 0.;
            for (n, b) in children.iter().zip(&mut boxes) {
                if let Some(op) = n.spaced().filter(|_| n.tex.is(Tex::TOP)) {
                    let flat = op.tex.is(Tex::FLAT).then_some(0.);
                    let usual = usual(op);
                    let side = |key, usual| {
                        let given = op.attribute(key).map(|v| length(v, 1., b.scale, self.em));
                        given.or(flat).map_or(usual, |v| v.max(0.))
                    };
                    b.r = side("rspace", usual[1]);
                    b.l = (side("lspace", usual[0]) - before).max(0.)
                }
                before = if n.tex.core == 0 { 0. } else { b.r }
            }
        }
        for b in boxes {
            out.append(b)
        }
        Ok(out.clean())
    }
    pub(super) fn token(self, n: &Node, grow: Option<Stretch>) -> Result<Boxed> {
        let mut chars = n.text.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        let accent = n.tex.is(Tex::ACCENT);
        let raised = |c: char| matches!(c as u32, 0x300..=0x36f | 0x1ab0..=0x1abe | 0x1dc0..=0x1dff | 0x20d0..=0x20ef);
        let mut variant = self.variant.unwrap_or(Variant::NORMAL);
        if n.name == "mi" && self.variant.is_none() && n.text.chars().skip(1).all(raised) {
            variant = Variant::ITALIC
        }
        if n.tex.is(Tex::VARIANT) {
            variant = Variant::ALTERNATIVE
        }
        let large = n.name == "mo" && n.tex.flags & 1 != 0;
        if large {
            variant = Variant::size(if n.tex.is(Tex::DISPLAY) { 2 } else { 1 })
        }
        // A sign of its own size, or one that has to reach a length.
        let sign = |vertical| if n.name == "mo" && n.tex.flags & 2 != 0 { sign(single, vertical) } else { None };
        let own = || n.attribute("minsize").is_some();
        let across = Stretch { vertical: true, size: [0.; 2], pair: false, settled: false };
        let grown = match grow {
            Some(g) => sign(g.vertical).map(|d| (d, g)),
            None => sign(true).filter(|_| own()).map(|d| (d, across)),
        };
        if let Some((d, g)) = grown {
            let mut b = self.stretched(n, d, g)?;
            if g.settled && !b.built {
                let natural = self.token(n, None)?;
                (b.w, b.h, b.d, b.ic, b.sk, b.core) =
                    (natural.w, natural.h, natural.d, natural.ic, natural.sk, natural.core)
            }
            return Ok(b);
        }
        let mut t = self.text(n, variant)?;
        if accent {
            t.transform(Point::new(pos(-t.w / 2.), 0.), 1.);
            t.w = 0.
        }
        t.core = Some(Core { char: single.is_some() && n.name != "mtext", large, ..t.core() });
        Ok(t)
    }
    fn text(self, n: &Node, variant: Variant) -> Result<Boxed> {
        let mut t = Boxed::empty();
        let count = n.text.chars().count();
        for (i, c) in n.text.chars().enumerate() {
            self.letter(&mut t, remap(n, c, i, count), variant)?
        }
        if count > 1 {
            t.sk = 0.
        }
        let mut t = t.clean();
        if matches!(n.name, "mi" | "mo") {
            t.w += t.ic
        } else {
            (t.ic, t.sk) = (0., 0.)
        }
        if n.name == "mo" && n.tex.flags & 4 != 0 {
            let up = (t.d - t.h) / 2. + 0.25;
            t.h += up;
            t.d -= up;
            t.transform(Point::new(0., pos(up)), 1.)
        }
        Ok(t)
    }
    fn letter(self, t: &mut Boxed, chars: Remapped, variant: Variant) -> Result<()> {
        for c in chars {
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
            self.draw(t, g, variant, 0)?;
            t.w += w;
            t.ic = ic;
            t.sk = sk
        }
        Ok(())
    }
    pub(super) fn glyph(self, v: Variant, c: char) -> Result<Glyph> {
        v.get(c).ok_or_else(|| Error::Unsupported(format!("math glyph U+{:04X} in variant {}", c as u32, v.0)))
    }
    pub(super) fn draw(self, t: &mut Boxed, g: Glyph, variant: Variant, depth: usize) -> Result<()> {
        self.work.set(self.work.get() + 1);
        if depth > 4 || self.work.get() > WORK {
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
pub(super) fn sign(c: Option<char>, vertical: bool) -> Option<&'static font::Delimiter> {
    c.and_then(font::delimiter).filter(|d| d.vertical == vertical)
}

type Remapped = std::iter::Chain<std::option::IntoIter<char>, std::str::Chars<'static>>;
// Quotes are primes, a hyphen is a minus and accents have their own signs.
fn remap(n: &Node, c: char, at: usize, count: usize) -> Remapped {
    let one = |c: char| Some(c).into_iter().chain("".chars());
    if n.tex.is(Tex::PRIMES) {
        return one(match c {
            '"' | '\u{201d}' | '\u{201e}' => '\u{2033}',
            '\'' | '\u{2019}' | '\u{201a}' => '\u{2032}',
            '`' | '\u{2018}' | '\u{201b}' => '\u{2035}',
            '\u{201c}' | '\u{201f}' => '\u{2036}',
            c => c,
        });
    }
    if n.name == "mo" && count == 1 && n.tex.is(Tex::ABOVE) {
        let text = match c as u32 {
            0x300 => "ˋ",
            0x301 => "ˊ",
            0x302 => "ˆ",
            0x303 => "˜",
            0x304 => "ˉ",
            0x306 => "˘",
            0x307 => "˙",
            0x308 => "¨",
            0x30a => "˚",
            0x30c => "ˇ",
            0x2192 => "\u{20d7}",
            0x2032 => "'",
            0x2033 => "''",
            0x2034 => "'''",
            0x2035 => "`",
            0x2036 => "``",
            0x2037 => "```",
            0x2057 => "''''",
            0x20d0 => "\u{21bc}",
            0x20d1 => "\u{21c0}",
            0x20d6 | 0x20ee => "\u{2190}",
            0x20e1 => "\u{2194}",
            0x20f0 => "*",
            0x20db => "...",
            0x20dc => "....",
            0x20ec => "\u{21c1}",
            0x20ed => "\u{21bd}",
            0x20ef => "\u{2192}",
            _ => return one(c),
        };
        return None.into_iter().chain(text.chars());
    }
    one(match c {
        '-' if n.name == "mo" && count == 1 || n.name == "mn" && at == 0 => '−',
        '\u{a0}' => ' ',
        c => c,
    })
}
