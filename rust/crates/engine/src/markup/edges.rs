//! White space as the expressions of 1.x take it, and the lines that open and
//! close a block. `char::is_whitespace` has U+0085, which JavaScript takes for
//! text, and lacks the byte-order mark.
use super::gfm;
use postext_parse::{arena::OPT_GFM, utf16::LineSpan};
use std::borrow::Cow;

pub(crate) fn space(c: char) -> bool {
    c == '\u{feff}' || c != '\u{85}' && c.is_whitespace()
}
pub(super) fn trim(s: &str) -> &str {
    s.trim_matches(space)
}
pub(super) fn trim_start(s: &str) -> &str {
    s.trim_start_matches(space)
}
pub(super) fn trim_end(s: &str) -> &str {
    s.trim_end_matches(space)
}

/// The attributes in the braces that end a line, `None` for a line without
/// them. Anything else after a name is not a directive.
pub(super) fn braces(rest: &str) -> Option<Option<&str>> {
    match trim(rest) {
        "" => Some(None),
        s => s.strip_prefix('{')?.strip_suffix('}').filter(|s| !s.contains('}')).map(Some),
    }
}

/// `:::name` or `:::name{…}`.
pub(super) fn directive(t: &str) -> Option<(&str, Option<&str>)> {
    let rest = trim_start(t.strip_prefix(":::")?);
    let name = rest.trim_start_matches(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let (name, rest) = rest.split_at(rest.len() - name.len());
    name.starts_with(|c: char| c.is_ascii_lowercase()).then_some((name, braces(rest)?))
}

/// The colons that open a composed page, and its attributes.
pub(super) fn page(t: &str) -> Option<(usize, Option<&str>)> {
    let rest = t.trim_start_matches(':');
    let colons = t.len() - rest.len();
    (colons >= 4).then_some((colons, braces(trim_start(rest).strip_prefix("page")?)?))
}

/// The number of colons of a bare fence.
pub(super) fn bare(t: &str) -> usize {
    let rest = t.trim_start_matches(':');
    if trim(rest).is_empty() { t.len() - rest.len() } else { 0 }
}

/// Whether a line closes a container, whatever stands before its colons.
pub(super) fn closes(line: &str) -> bool {
    bare(trim(line)) == 3
}

/// The input for the scanner of blocks. It takes U+0085 for a space and any
/// two lines with a bar for a table, which 1.x does not in the texts that this
/// reader completes. Both characters become others of the same length, which
/// open nothing. The words of the blocks still come from the input itself.
pub(super) fn scanned<'a>(input: &'a str, flags: u32) -> Cow<'a, str> {
    let mut out = Cow::Borrowed(input);
    if input.contains('\u{85}') {
        out = Cow::Owned(input.replace('\u{85}', "\u{80}"));
    }
    if flags & OPT_GFM != 0 && input.contains('|') {
        let mut lines = vec![];
        postext_parse::utf16::index_lines(input, &mut lines);
        for bars in lines.iter().enumerate().filter_map(|(k, l)| gfm::false_table(input, &lines, k).then_some(l)) {
            let range = bars.byte_start as usize..bars.byte_end as usize;
            let line = out[range.clone()].replace('|', "\\");
            out.to_mut().replace_range(range, &line);
        }
    }
    out
}

/// The lines `::section{…}` of 1.78, which 1.x takes for blank lines.
pub(super) fn sections(body: &str) -> Vec<std::ops::Range<usize>> {
    let mut found = vec![];
    if !body.contains("::section") {
        return found;
    }
    let mut code = None;
    let mut start = 0;
    for raw in body.split_inclusive('\n') {
        let t = trim(raw);
        let marker =
            t.chars().next().filter(|c| matches!(c, '`' | '~') && t.bytes().take_while(|&b| b == *c as u8).count() > 2);
        if let Some(marker) = marker {
            match code {
                None => code = Some(marker),
                Some(open) if open == marker => code = None,
                _ => (),
            }
        } else if code.is_none() && t.strip_prefix("::section").is_some_and(|rest| braces(rest).is_some()) {
            let lead = start + raw.len() - trim_start(raw).len();
            found.push(lead..lead + t.len());
        }
        start += raw.len();
    }
    found
}

/// The last line before `i` that is not blank.
pub(super) fn before<'a>(src: &'a str, lines: &[LineSpan], i: usize) -> Option<(usize, &'a str)> {
    let blank = postext_parse::edges::is_blank_line;
    lines[..i].iter().enumerate().rev().map(|(k, l)| (k, l.slice(src))).find(|(_, s)| !blank(s))
}
