//! IDML exchange uses four decimal places and distinct escaping for text
//! and double-quoted attributes. InDesign normalizes literal whitespace
//! inside attributes on input, so it must be written as references.
use std::fmt::{self, Display, Formatter, Write};

pub(super) const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub(super) const PKG: &str = r#"xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging" DOMVersion="8.0""#;

pub(super) fn part(name: &str) -> String {
    format!("{HEAD}<idPkg:{name} {PKG}>")
}

pub(super) struct N(pub f64);
impl Display for N {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let scaled = self.0 * 10_000.;
        if !scaled.is_finite() {
            return f.write_str("0");
        }
        // The exchange contract rounds ties toward positive infinity.
        let lower = scaled.floor();
        let value = if scaled - lower >= 0.5 { lower + 1. } else { lower };
        if value == 0. { f.write_str("0") } else { (value / 10_000.).fmt(f) }
    }
}

pub(super) struct Attr<'a>(pub &'a str);
pub(super) struct Body<'a>(pub &'a str);
fn escape(s: &str, f: &mut Formatter<'_>, attr: bool) -> fmt::Result {
    let mut at = 0;
    for (i, c) in s.char_indices() {
        let code = match c {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' if attr => "&quot;",
            '\n' if attr => "&#xA;",
            '\t' if attr => "&#x9;",
            '\r' if attr => "&#xD;",
            '\n' | '\t' | '\r' => continue,
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => "",
            _ => continue,
        };
        f.write_str(&s[at..i])?;
        f.write_str(code)?;
        at = i + c.len_utf8();
    }
    f.write_str(&s[at..])
}
impl Display for Attr<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        escape(self.0, f, true)
    }
}
impl Display for Body<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        escape(self.0, f, false)
    }
}

pub(super) fn attr(out: &mut String, key: &str, value: impl Display) {
    write!(out, r#" {key}="{value}""#).expect("String writer");
}
pub(super) fn numbers(values: impl IntoIterator<Item = f64>) -> String {
    let mut out = String::new();
    for x in values {
        if !out.is_empty() {
            out.push(' ')
        }
        write!(out, "{}", N(x)).expect("String writer");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attribute_whitespace_and_body_quotes() {
        let s = "\"&'\t\n\r💡\0\u{fffe}<>";
        assert_eq!(Attr(s).to_string(), "&quot;&amp;'&#x9;&#xA;&#xD;💡&lt;&gt;");
        assert_eq!(Body(s).to_string(), "\"&amp;'\t\n\r💡&lt;&gt;");
    }
    #[test]
    fn decimal_ties_are_asymmetric() {
        assert_eq!(
            numbers([-0., 0.00005, -0.00005, -0.03125, 0.03125, -8.7, 99.]),
            "0 0.0001 0 -0.0312 0.0313 -8.7 99"
        );
    }
}
