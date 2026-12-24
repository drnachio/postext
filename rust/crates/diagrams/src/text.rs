//! Words of a diagram: measured in the face they are set in and broken into
//! lines at the widest a node lets them run. They are never hyphenated.
use std::sync::Arc;

/// White space as the reference parsers understand it.
pub(crate) fn is_space(c: char) -> bool {
    c == '\u{feff}' || c != '\u{85}' && c.is_whitespace()
}
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}
/// The first `n` UTF-16 units, never half a character.
pub(crate) fn first_units(s: &str, n: usize) -> &str {
    let mut units = 0;
    let end = s.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > n
    });
    &s[..end.map_or(s.len(), |(i, _)| i)]
}
/// A number as written in a source, `None` when it is not one.
pub(crate) fn number(s: &str) -> Option<f64> {
    let s = trim(s);
    if s.is_empty() {
        return Some(0.);
    }
    let plain = s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'));
    if plain { s.parse().ok() } else { None }
}
/// A number in its shortest form, as the drawing and its words print it.
/// Very small and very large ones are in powers of ten.
pub(crate) fn plain(n: f64) -> String {
    if n == 0. {
        return "0".into();
    }
    if !(1e-6..1e21).contains(&n.abs()) {
        let text = format!("{n:e}");
        return if text.contains("e-") { text } else { text.replace('e', "e+") };
    }
    let near = n.to_string();
    // Half way between two numbers of the same length, the even one stands.
    // Only a large number has so few digits left after the point.
    if n.abs() >= 1e9
        && let Some((_, part)) = near.split_once('.')
        && matches!(near.as_bytes().last(), Some(b'1' | b'3' | b'5' | b'7' | b'9'))
    {
        let half = format!("{n:.*}", part.len() + 24);
        let even = &half[..half.len() - 24];
        if half[even.len()..].trim_end_matches('0') == "5" && even.parse() == Ok(n) {
            return even.into();
        }
    }
    near
}
/// Half up, whatever the sign.
pub(crate) fn round(n: f64) -> f64 {
    let floor = n.floor();
    if n - floor >= 0.5 { floor + 1. } else { floor }
}
/// A length to two decimals.
pub(crate) fn num(n: f64) -> String {
    plain(round(n * 100.) / 100.)
}

/// A number with that many decimals, always written. Half goes up.
pub(crate) fn fixed(n: f64, decimals: usize) -> String {
    // The only numbers half way between two are odd parts of this one.
    let part = f64::from(1u32 << (decimals + 1));
    if n > 0. && (n * part) % 2. == 1. {
        let unit = 10f64.powi(decimals as i32);
        return format!("{:.decimals$}", (n * unit).ceil() / unit);
    }
    format!("{n:.decimals$}")
}

/// The face some words are set in.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// Family of the book.
    pub family: Arc<str>,
    /// Size in pixels.
    pub size: f64,
    /// Weight, 400 being the regular one.
    pub weight: u16,
    /// Slanted.
    pub italic: bool,
}

/// The width in pixels of some words in a face.
pub type Measure<'a> = dyn Fn(&str, &Face) -> f64 + 'a;

/// Words broken into lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SetText {
    pub lines: Vec<String>,
    pub widths: Vec<f64>,
    pub width: f64,
    /// Advance from one line to the next.
    pub line_height: f64,
    pub height: f64,
    /// Baseline of the first line below the top.
    pub ascent: f64,
}

pub(crate) fn line_height(size: f64) -> f64 {
    size * 1.22
}

/// Break `text` into lines no wider than `widest`. A word wider than that
/// stands alone.
pub(crate) fn set(text: &str, face: &Face, widest: f64, measure: &Measure<'_>) -> SetText {
    let mut out = SetText::default();
    let space = measure(" ", face);
    for line in text.split('\n') {
        let mut current = String::new();
        let mut width = 0.;
        for word in line.split([' ', '\t']).filter(|w| !w.is_empty()) {
            let own = measure(word, face);
            if current.is_empty() {
                current.push_str(word);
                width = own;
            } else if width + space + own > widest {
                out.lines.push(std::mem::replace(&mut current, word.into()));
                out.widths.push(std::mem::replace(&mut width, own));
            } else {
                current.push(' ');
                current.push_str(word);
                width = width + space + own;
            }
        }
        if !current.is_empty() || text.contains('\n') {
            out.lines.push(current);
            out.widths.push(width);
        }
    }
    out.width = out.widths.iter().copied().fold(0., f64::max);
    out.line_height = line_height(face.size);
    out.height = out.lines.len() as f64 * out.line_height;
    out.ascent = face.size * 0.93;
    out
}

/// The number that some words begin with.
pub(crate) fn leading_number(s: &str) -> Option<f64> {
    let found = crate::pattern::re!(r"^\s*([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)").find(s)?;
    found.at(1).trim_end_matches('.').parse().ok()
}
