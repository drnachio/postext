use std::fmt::{Display, Formatter, Result};

#[cfg(feature = "publication")]
/// Text or a quoted attribute, independent of the XML-based output format.
pub(crate) struct Xml<'a>(pub &'a str);
/// XML in attribute values quoted exclusively with double quotes or element text.
pub(crate) struct DoubleQuoted<'a>(pub &'a str);
impl Display for DoubleQuoted<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        escape(self.0, f, false)
    }
}
#[cfg(feature = "publication")]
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
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => "\u{fffd}",
            _ => continue,
        };
        f.write_str(&value[start..i])?;
        f.write_str(code)?;
        start = i + c.len_utf8();
    }
    f.write_str(&value[start..])
}
