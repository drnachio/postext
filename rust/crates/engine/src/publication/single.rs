//! Figures in one ink (`diagramStyle.singleInk`): each color of an SVG
//! becomes a tint of the ink, as strong as the color is dark.
use crate::Color;
use std::borrow::Cow;
use std::fmt::Write;

/// Written on the root element. A second pass would lighten every color.
const MARK: &str = "data-postext-single-ink";

fn mix(ink: Color, strength: f64) -> [u8; 3] {
    [ink.r, ink.g, ink.b].map(|c| (255. + (f64::from(c) - 255.) * strength + 0.5).floor().clamp(0., 255.) as u8)
}

fn tint([r, g, b]: [f64; 3], ink: Color) -> [u8; 3] {
    mix(ink, 1. - (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.)
}

/// How strong a tint of `ink` this color is, from paper to the full ink.
/// `None` for a color that recoloring left alone, such as a default black.
#[cfg(feature = "pdf")]
pub(super) fn strength(color: Color, ink: Color) -> Option<f64> {
    let (c, k) = ([color.r, color.g, color.b].map(f64::from), [ink.r, ink.g, ink.b].map(f64::from));
    // The channel that the ink darkens most measures the strength best.
    let best = (1..3).fold(0, |a, b| if k[b] < k[a] { b } else { a });
    let span = 255. - k[best];
    if span < 1. {
        return c.iter().all(|v| *v > 254.).then_some(0.);
    }
    let s = (255. - c[best]) / span;
    if !(-0.01..=1.01).contains(&s) {
        return None;
    }
    let s = s.clamp(0., 1.);
    let near = c.iter().zip(k).all(|(c, k)| (255. + (k - 255.) * s - c).abs() <= 1.5);
    near.then_some((s * 10000.).round() / 10000.)
}

fn hex(out: &mut String, [r, g, b]: [u8; 3]) {
    let _ = write!(out, "#{r:02x}{g:02x}{b:02x}");
}

/// The start of the root `<svg` tag. One inside a comment does not count.
fn root(svg: &str) -> Option<usize> {
    let mut from = 0;
    loop {
        let at = from + svg[from..].find("<svg")?;
        from = at + 4;
        if !svg[from..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>') {
            continue;
        }
        let open = svg[..at].rfind("<!--");
        if open.is_none_or(|o| svg[o + 4..].find("-->").is_some_and(|c| o + 4 + c < at)) {
            return Some(at);
        }
    }
}

struct Scan<'a> {
    rest: &'a str,
}

impl<'a> Scan<'a> {
    fn spaces(&mut self) -> bool {
        let next = self.rest.trim_start();
        let any = next.len() != self.rest.len();
        self.rest = next;
        any
    }
    fn take(&mut self, c: char) -> bool {
        self.rest.strip_prefix(c).map(|r| self.rest = r).is_some()
    }
    fn number(&mut self, signed: bool) -> Option<&'a str> {
        let b = self.rest.as_bytes();
        let sign = usize::from(signed && matches!(b.first(), Some(b'+' | b'-')));
        let digits = |from: usize| from + b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let mut end = digits(sign);
        if b.get(end) == Some(&b'.') && b.get(end + 1).is_some_and(u8::is_ascii_digit) {
            end = digits(end + 1);
        }
        let (number, rest) = self.rest.split_at(end);
        (end > sign).then(|| {
            self.rest = rest;
            number
        })
    }
    /// A number, or a share of `whole` with its sign after it.
    fn part(&mut self) -> Option<(f64, bool, &'a str)> {
        let n = self.number(false)?;
        Some((n.parse().ok()?, self.take('%'), n))
    }
    fn between(&mut self) -> Option<()> {
        let spaces = self.spaces();
        if self.take(',') {
            self.spaces();
            return Some(());
        }
        spaces.then_some(())
    }
    /// The opacity as it is written out, and the closing bracket.
    fn end(&mut self) -> Option<Option<String>> {
        self.spaces();
        let mut alpha = None;
        if self.take(',') || self.take('/') {
            self.spaces();
            let (n, share, text) = self.part()?;
            alpha = Some(if share { format!("{}", (n * 100.).round() / 10000.) } else { text.into() });
            self.spaces();
        }
        self.take(')').then_some(alpha)
    }
}

type Function = ([f64; 3], Option<String>);

fn rgb<'a>(scan: &mut Scan<'a>) -> Option<Function> {
    let mut c = [0.; 3];
    for (i, slot) in c.iter_mut().enumerate() {
        if i > 0 {
            scan.between()?;
        }
        let (n, share, _) = scan.part()?;
        *slot = if share { n / 100. * 255. } else { n };
    }
    let alpha = scan.end()?;
    c.iter().all(|v| (0. ..=255.).contains(v)).then_some((c, alpha))
}

fn hsl<'a>(scan: &mut Scan<'a>) -> Option<Function> {
    let hue: f64 = scan.number(true)?.parse().ok()?;
    let mut turns = hue / 360.;
    for (unit, whole) in [("deg", 360.), ("grad", 400.), ("rad", std::f64::consts::TAU), ("turn", 1.)] {
        if scan.rest.get(..unit.len()).is_some_and(|u| u.eq_ignore_ascii_case(unit)) {
            scan.rest = &scan.rest[unit.len()..];
            turns = hue / whole;
            break;
        }
    }
    let mut share = || {
        scan.between()?;
        let (n, share, _) = scan.part()?;
        (share && n <= 100.).then_some(n / 100.)
    };
    let (s, l) = (share()?, share()?);
    let alpha = scan.end()?;
    let h = turns.rem_euclid(1.) * 6.;
    let c = (1. - (2. * l - 1.).abs()) * s;
    let x = c * (1. - (h % 2. - 1.).abs());
    let rgb = match h as u8 {
        0 => [c, x, 0.],
        1 => [x, c, 0.],
        2 => [0., c, x],
        3 => [0., x, c],
        4 => [x, 0., c],
        _ => [c, 0., x],
    };
    Some((rgb.map(|v| (v + l - c / 2.) * 255.), alpha))
}

/// A color function at the start of `text`, as a tint, and what follows it.
fn function(text: &str, ink: Color) -> Option<(String, &str)> {
    let name = text.get(..3)?;
    let read: fn(&mut Scan<'_>) -> Option<Function> = if name.eq_ignore_ascii_case("rgb") {
        rgb
    } else if name.eq_ignore_ascii_case("hsl") {
        hsl
    } else {
        return None;
    };
    let mut scan = Scan { rest: &text[3..] };
    let _ = scan.take('a') || scan.take('A');
    scan.take('(').then_some(())?;
    scan.spaces();
    let (color, alpha) = read(&mut scan)?;
    let [r, g, b] = tint(color, ink);
    let out = match alpha {
        Some(a) => format!("rgba({r}, {g}, {b}, {a})"),
        None => format!("rgb({r}, {g}, {b})"),
    };
    Some((out, scan.rest))
}

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` at the start of `text`. A
/// reference to an element of the drawing can look like one.
fn literal<'a>(before: &str, text: &'a str, ink: Color) -> Option<(String, &'a str)> {
    let digits = text[1..].bytes().take_while(u8::is_ascii_hexdigit).count();
    let (code, rest) = text.split_at(digits + 1);
    if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let before = before.trim_end_matches(['"', '\'']).trim_end();
    if before.ends_with("url(") || before.strip_suffix('=').is_some_and(|b| b.trim_end().ends_with("href")) {
        return None;
    }
    let color = Color::from_hex(code)?;
    let mut out = String::new();
    hex(&mut out, tint([color.r, color.g, color.b].map(f64::from), ink));
    if matches!(digits, 4 | 8) {
        let _ = write!(out, "{:02x}", color.a);
    }
    Some((out, rest))
}

/// `white` or `black` at the start of `text`, where it is the value of a paint.
fn keyword<'a>(before: &str, text: &'a str, ink: Color) -> Option<(String, &'a str)> {
    let black = text.starts_with("black");
    let rest = if black { &text[5..] } else { text.strip_prefix("white")? };
    if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let quoted = before.strip_suffix("=\"").or_else(|| before.strip_suffix("='"));
    let property = quoted.or_else(|| before.trim_end().strip_suffix(':'))?;
    let paints = ["fill", "stroke", "color"].iter().any(|p| property.ends_with(p));
    paints.then(|| {
        let mut out = String::new();
        hex(&mut out, if black { [ink.r, ink.g, ink.b] } else { [255; 3] });
        (out, rest)
    })
}

/// The drawing in tints of `ink`. One that carries the mark stays as it is.
pub(super) fn recolor(svg: &str, ink: Color) -> Cow<'_, str> {
    let start = root(svg);
    if let Some(at) = start {
        let tag = &svg[at..at + svg[at..].find('>').unwrap_or(svg.len() - at)];
        if tag.contains(MARK) {
            return Cow::Borrowed(svg);
        }
    }
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg;
    let mut mark = start.map(|at| at + 4);
    while let Some(at) = rest.find(['#', 'r', 'R', 'h', 'H', 'w', 'b']) {
        let here = svg.len() - rest.len() + at;
        let (before, text) = (&svg[..here], &rest[at..]);
        if let Some(end) = mark.filter(|m| here >= *m) {
            // The colors come after the start of the root.
            let done = svg.len() - rest.len();
            out.push_str(&svg[done..end]);
            let _ = write!(out, " {MARK}=\"");
            hex(&mut out, [ink.r, ink.g, ink.b]);
            out.push('"');
            rest = &svg[end..];
            mark = None;
            continue;
        }
        out.push_str(&rest[..at]);
        let found = match text.as_bytes()[0] {
            b'#' => literal(before, text, ink),
            b'w' | b'b' => keyword(before, text, ink),
            _ => function(text, ink),
        };
        if let Some((color, after)) = found {
            out.push_str(&color);
            rest = after;
        } else {
            out.push_str(&text[..1]);
            rest = &text[1..];
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Color = Color::rgb(0x29, 0x5a, 0xa3);

    fn body(text: &str) -> String {
        let out = recolor(&format!("<svg>{text}</svg>"), INK).into_owned();
        let head = "<svg data-postext-single-ink=\"#295aa3\">";
        out.strip_prefix(head).expect("the mark").strip_suffix("</svg>").unwrap().into()
    }

    #[test]
    fn colors_become_tints() {
        // Written by `applySingleInkToSvg` of 1.x.
        for (from, to) in include_str!("single_cases.txt").lines().filter_map(|l| l.split_once(" => ")) {
            assert_eq!(body(from), to, "{from}");
        }
    }

    #[test]
    fn a_reference_is_not_a_color() {
        for text in [
            "<rect fill=\"url(#fade)\"/>",
            "<rect fill=\"url('#abc')\"/>",
            "<use href=\"#add\"/>",
            "<use xlink:href='#bad'/>",
            "<text>#1234567 rgb(1) hsl(1, 2, 3) black</text>",
        ] {
            assert_eq!(body(text), text);
        }
    }

    #[test]
    fn a_drawing_is_recolored_once() {
        let once = recolor("<?xml version='1.0'?><!-- <svg> #000 --><svg fill='#000'/>", INK).into_owned();
        assert!(once.ends_with("<svg data-postext-single-ink=\"#295aa3\" fill='#295aa3'/>"), "{once}");
        assert_eq!(recolor(&once, INK), once);
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn a_tint_gives_back_its_strength() {
        for s in [0., 0.25, 0.5, 1.] {
            let [r, g, b] = mix(INK, s);
            assert!((strength(Color::rgb(r, g, b), INK).unwrap() - s).abs() < 0.005);
        }
        assert_eq!(strength(Color::BLACK, INK), None);
        assert_eq!(strength(Color::rgb(200, 30, 30), INK), None);
    }
}
