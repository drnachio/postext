//! The ISBN of a book and its bar code: the EAN-13 symbol with its
//! optional add-on of five digits (GS1 General Specifications, 5.2).
use std::fmt::Write;

/// Why an ISBN cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsbnError {
    /// It has characters other than digits, hyphens and spaces.
    Characters,
    /// It has neither 10 nor 13 digits.
    Length,
    /// Its 13 digits do not start with 978 or 979.
    Prefix,
    /// Its check digit is another one.
    Checksum,
}

impl IsbnError {
    /// The name in the reports of 1.x.
    pub fn name(self) -> &'static str {
        match self {
            Self::Characters => "chars",
            Self::Length => "length",
            Self::Prefix => "prefix",
            Self::Checksum => "checksum",
        }
    }
}

fn bare(raw: &str) -> &str {
    let text = raw.trim();
    let Some(rest) = text.get(..4).filter(|s| s.eq_ignore_ascii_case("isbn")).map(|_| &text[4..]) else { return text };
    let rest = rest.strip_prefix("-10").or_else(|| rest.strip_prefix("-13")).unwrap_or(rest);
    rest.strip_prefix(':').unwrap_or(rest).trim_start()
}

fn hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2015}')
}

fn check_digit(digits: &[u8]) -> u8 {
    let sum: u32 = digits[..12].iter().enumerate().map(|(i, d)| u32::from(*d) * if i % 2 == 0 { 1 } else { 3 }).sum();
    ((10 - sum % 10) % 10) as u8
}

/// The thirteen digits of an ISBN as it is written, with or without
/// hyphens. An ISBN of ten digits is converted.
///
/// ```
/// use postext_engine::cover::{isbn13, IsbnError};
/// assert_eq!(isbn13("ISBN 0-306-40615-2").as_deref(), Ok("9780306406157"));
/// assert_eq!(isbn13("978-0-306-40615-8"), Err(IsbnError::Checksum));
/// ```
pub fn isbn13(raw: &str) -> Result<String, IsbnError> {
    let text: String = bare(raw).chars().filter(|c| !c.is_whitespace() && !hyphen(*c)).collect();
    let digit = |c: char| c.to_digit(10).map(|d| d as u8);
    if text.is_ascii() && text.len() == 10 && text[..9].bytes().all(|c| c.is_ascii_digit()) {
        let last = text.chars().last().and_then(|c| if matches!(c, 'x' | 'X') { Some(10) } else { digit(c) });
        if let Some(last) = last {
            let mut digits: Vec<u8> = text[..9].chars().filter_map(digit).collect();
            let sum: u32 = digits.iter().zip((2..=10_u32).rev()).map(|(d, by)| u32::from(*d) * by).sum();
            if !(sum + u32::from(last)).is_multiple_of(11) {
                return Err(IsbnError::Checksum);
            }
            digits.splice(..0, [9, 7, 8]);
            digits.push(0);
            digits[12] = check_digit(&digits);
            return Ok(digits.iter().map(|d| char::from(b'0' + d)).collect());
        }
    }
    if !text.chars().all(|c| c.is_ascii_digit() || matches!(c, 'x' | 'X')) {
        return Err(IsbnError::Characters);
    }
    let digits: Vec<u8> = text.chars().filter_map(digit).collect();
    if digits.len() != 13 || text.len() != 13 {
        return Err(IsbnError::Length);
    }
    if !text.starts_with("978") && !text.starts_with("979") {
        return Err(IsbnError::Prefix);
    }
    if check_digit(&digits) == digits[12] { Ok(text) } else { Err(IsbnError::Checksum) }
}

/// Seven modules of each digit in the left half with odd parity.
const ODD: [u8; 10] = [0x0d, 0x19, 0x13, 0x3d, 0x23, 0x31, 0x2f, 0x3b, 0x37, 0x0b];
/// The digits of the left half with even parity, by the first digit.
const EAN13: [&str; 10] =
    ["AAAAAA", "AABABB", "AABBAB", "AABBBA", "ABAABB", "ABBAAB", "ABBBAA", "ABABAB", "ABABBA", "ABBABA"];
/// The same for an add-on, by its check digit.
const EAN5: [&str; 10] = ["BBAAA", "BABAA", "BAABA", "BAAAB", "ABBAA", "AABBA", "AAABB", "ABABA", "ABAAB", "AABAB"];

struct Bar {
    x: usize,
    width: usize,
    guard: bool,
}

fn modules(digit: u8, set: char) -> impl Iterator<Item = bool> {
    let odd = ODD[usize::from(digit)];
    let bits = match set {
        'A' => odd,
        'C' => !odd & 0x7f,
        // The right half read backwards.
        _ => (!odd & 0x7f).reverse_bits() >> 1,
    };
    (0..7).rev().map(move |i| bits >> i & 1 == 1)
}

fn bars(pattern: &[bool], offset: usize, guard: impl Fn(usize) -> bool) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    for (i, _) in pattern.iter().enumerate().filter(|(_, on)| **on) {
        match out.last_mut() {
            Some(last) if last.x + last.width == offset + i && last.guard == guard(i) => last.width += 1,
            _ => out.push(Bar { x: offset + i, width: 1, guard: guard(i) }),
        }
    }
    out
}

fn symbol(digits: &[u8]) -> Vec<Bar> {
    let edge = [true, false, true];
    let mut pattern = edge.to_vec();
    for (digit, set) in digits[1..7].iter().zip(EAN13[usize::from(digits[0])].chars()) {
        pattern.extend(modules(*digit, set));
    }
    pattern.extend([false, true, false, true, false]);
    digits[7..].iter().for_each(|digit| pattern.extend(modules(*digit, 'C')));
    pattern.extend(edge);
    bars(&pattern, 0, |i| i < 3 || (45..50).contains(&i) || i >= 92)
}

const GAP: usize = 9;

fn add_on(digits: &[u8]) -> (Vec<Bar>, usize) {
    let odd = digits.iter().step_by(2).map(|d| u32::from(*d)).sum::<u32>();
    let even = digits.iter().skip(1).step_by(2).map(|d| u32::from(*d)).sum::<u32>();
    let mut pattern = vec![true, false, true, true];
    for (i, (digit, set)) in digits.iter().zip(EAN5[((3 * odd + 9 * even) % 10) as usize].chars()).enumerate() {
        if i > 0 {
            pattern.extend([false, true]);
        }
        pattern.extend(modules(*digit, set));
    }
    (bars(&pattern, 95 + GAP, |_| false), pattern.len())
}

/// The line over the bars. The groups of digits are kept when they are
/// written, since only the table of the agency can tell them.
fn caption(raw: &str, digits: &str) -> String {
    let written = bare(raw);
    let gap = |c: char| matches!(c, '-' | '\u{2010}' | ' ');
    let groups: Vec<&str> = written.split(gap).collect();
    let grouped = groups.len() == 5
        && matches!(groups[0], "978" | "979")
        && groups[4].len() == 1
        && groups.iter().all(|group| !group.is_empty() && group.bytes().all(|c| c.is_ascii_digit()));
    if grouped { format!("ISBN {}", groups.join("-")) } else { format!("ISBN {digits}") }
}

/// A bar code as a drawing in millimetres.
pub(super) struct Barcode {
    pub svg: String,
    pub width: f64,
    pub height: f64,
}

const DIGIT: f64 = 9.;
const CAPTION: f64 = 9.5;
const FOOT: f64 = 2.75;

/// Draw the bar code of an ISBN on white, so that it reads on any cover.
pub(super) fn barcode(isbn: &str, add: Option<&str>, magnification: f64) -> Option<Barcode> {
    let n = |value: f64| super::read::round(value, 1e3);
    let digits = isbn13(isbn).ok()?;
    let numbers = |text: &str| text.bytes().map(|c| c - b'0').collect::<Vec<u8>>();
    let add = add.filter(|text| text.len() == 5 && text.bytes().all(|c| c.is_ascii_digit()));
    let scale = magnification.clamp(0.8, 2.);
    let x = 0.33 * scale;
    let top = CAPTION * x * 1.25;
    let bar = 22.85 * scale;
    let longer = 5. * x;
    let left = 11. * x;
    let extra = add.map(|text| (text, add_on(&numbers(text))));
    let modules = extra.as_ref().map_or(95. + 7., |(_, (_, width))| (95 + GAP + width + 5) as f64);
    let width = left + modules * x;
    let line = top + bar + DIGIT * x * 0.95;
    let height = line + FOOT * x;
    let mut bodies = String::new();
    let mut texts = String::new();
    let rects = |out: &mut String, bars: &[Bar], top: f64, height: f64, longer: f64| {
        for b in bars {
            let tall = height + if b.guard { longer } else { 0. };
            let (x0, w) = (left + b.x as f64 * x, b.width as f64 * x);
            _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>", n(x0), n(top), n(w), n(tall));
        }
    };
    let text = |out: &mut String, text: &str, at: f64, y: f64, size: f64, anchor: &str| {
        let (at, y, size) = (n(at), n(y), n(size));
        _ = write!(out, "<text x=\"{at}\" y=\"{y}\" font-size=\"{size}\" text-anchor=\"{anchor}\">{text}</text>");
    };
    rects(&mut bodies, &symbol(&numbers(&digits)), top, bar, longer);
    if let Some((digits, (bars, _))) = &extra {
        // The bars of the add-on start below its digits.
        rects(&mut bodies, bars, top + DIGIT * x, bar + longer - DIGIT * x, 0.);
        for (i, digit) in digits.char_indices() {
            let at = left + (95. + GAP as f64 + 4. + i as f64 * 9. + 3.5) * x;
            text(&mut bodies, digit.encode_utf8(&mut [0; 4]), at, top + DIGIT * x * 0.85, DIGIT * x, "middle");
        }
    }
    text(&mut texts, &caption(isbn, &digits), left + (95. / 2.) * x, top * 0.8, CAPTION * x, "middle");
    text(&mut texts, &digits[..1], left - 1.5 * x, line, DIGIT * x, "end");
    for (i, digit) in digits.char_indices().skip(1) {
        let module = if i < 7 { 3. + (i - 1) as f64 * 7. } else { 50. + (i - 7) as f64 * 7. } + 3.5;
        text(&mut texts, digit.encode_utf8(&mut [0; 4]), left + module * x, line, DIGIT * x, "middle");
    }
    let (w, h) = (n(width), n(height));
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\
         <rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#fff\"/><g fill=\"#000\">{bodies}</g>\
         <g fill=\"#000\" font-family=\"'OCR-B', 'OCR B', Arial, sans-serif\">{texts}</g></svg>"
    );
    Some(Barcode { svg, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbns_are_read_as_written() {
        assert_eq!(isbn13("ISBN-13: 978-0-306-40615-7").unwrap(), "9780306406157");
        assert_eq!(isbn13("080442957X").unwrap(), "9780804429573");
        for (text, error) in [
            ("978-0-306-40615-a", IsbnError::Characters),
            ("978", IsbnError::Length),
            ("9770306406157", IsbnError::Prefix),
            ("0306406153", IsbnError::Checksum),
            ("", IsbnError::Length),
            ("١٢٣", IsbnError::Characters),
        ] {
            assert_eq!(isbn13(text), Err(error), "{text}");
        }
    }

    #[test]
    fn a_symbol_has_its_modules() {
        let digits: Vec<u8> = "9780306406157".bytes().map(|c| c - b'0').collect();
        let bars = symbol(&digits);
        assert_eq!((bars.len(), bars.iter().filter(|b| b.guard).count()), (30, 6));
        assert_eq!(bars.last().map(|b| b.x + b.width), Some(95));
        assert_eq!(add_on(&[5, 1, 9, 9, 5]).1, 47);
        assert_eq!(caption("978 0 306 40615 7", ""), "ISBN 978-0-306-40615-7");
        assert_eq!(caption("9780306406157", "9780306406157"), "ISBN 9780306406157");
        assert!(barcode("978-0-306-40615-7", Some("51995"), 1.).unwrap().svg.contains(">9</text>"));
        assert!(barcode("nothing", None, 1.).is_none());
    }
}
