use std::fmt::{Display, Formatter, Result};

impl From<std::fmt::Error> for crate::Error {
    fn from(_: std::fmt::Error) -> Self {
        Self::Export("invalid drawing coordinate".into())
    }
}

/// Text or a quoted attribute, independent of the XML-based output format.
pub(super) struct Xml<'a>(pub &'a str);
impl Display for Xml<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut start = 0;
        for (i, c) in self.0.char_indices() {
            let code = match c {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\'' => "&#39;",
                '\u{9}' | '\u{a}' | '\u{d}' => continue,
                '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => "\u{fffd}",
                _ => continue,
            };
            f.write_str(&self.0[start..i])?;
            f.write_str(code)?;
            start = i + c.len_utf8();
        }
        f.write_str(&self.0[start..])
    }
}

/// Compact fixed-point coordinates with sufficient precision for design
/// space to page transforms. Avoid scientific notation in interchange.
pub(super) struct Number(pub f64);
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
