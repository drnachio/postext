use std::fmt::{Display, Formatter, Result};

/// Compact fixed-point coordinates with sufficient precision for design
/// space to page transforms. Avoid scientific notation in interchange.
pub(crate) struct Number(pub f64);
impl Display for Number {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let value = self.0;
        if !value.is_finite() {
            return Err(std::fmt::Error);
        }
        if value.abs() > 1e10 {
            return write!(f, "{value:.8}");
        }
        let scaled = (value * 100_000_000.0).round() as i64;
        if scaled < 0 {
            f.write_str("-")?;
        }
        let n = scaled.unsigned_abs();
        let frac = n % 100_000_000;
        write!(f, "{}", n / 100_000_000)?;
        if frac != 0 {
            let mut r = frac;
            let mut width = 8;
            while r.is_multiple_of(10) {
                r /= 10;
                width -= 1;
            }
            write!(f, ".{r:0width$}")?;
        }
        Ok(())
    }
}

/// Text or a quoted attribute, independent of the XML-based output format.
pub(crate) struct Xml<'a>(pub &'a str);
/// XML in attribute values quoted exclusively with double quotes or element text.
pub(crate) struct DoubleQuoted<'a>(pub &'a str);
impl Display for DoubleQuoted<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        escape(self.0, f, false)
    }
}
impl Display for Xml<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        escape(self.0, f, true)
    }
}
fn escape(value: &str, f: &mut Formatter<'_>, apostrophes: bool) -> Result {
    let mut start = 0;
    for (i, c) in value.char_indices() {
        let code = match c {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' if apostrophes => "&#39;",
            '\u{9}' | '\u{a}' | '\u{d}' => continue,
            c if forbidden(c) => "\u{fffd}",
            _ => continue,
        };
        f.write_str(&value[start..i])?;
        f.write_str(code)?;
        start = i + c.len_utf8();
    }
    f.write_str(&value[start..])
}

/// Whether XML has no way to write a character.
fn forbidden(c: char) -> bool {
    matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}
/// A text as it is read back from the XML that it was written in.
pub(crate) fn readable(text: String) -> String {
    if text.contains(forbidden) { text.replace(forbidden, "\u{fffd}") } else { text }
}
