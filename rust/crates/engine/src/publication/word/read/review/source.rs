//! Lines of a chapter by their UTF-16 offsets.
use std::ops::Range;

pub(super) fn space(u: u16) -> bool {
    matches!(u, 9..=13 | 32 | 0xa0 | 0x3000)
}
pub(super) fn blank(s: &[u16]) -> bool {
    s.iter().all(|&u| space(u))
}
pub(super) fn line_start(s: &[u16], at: usize) -> usize {
    s[..at].iter().rposition(|&u| u == 10).map_or(0, |p| p + 1)
}
pub(super) fn line_end(s: &[u16], at: usize) -> usize {
    s[at..].iter().position(|&u| u == 10).map_or(s.len(), |p| at + p)
}
pub(super) fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}
/// The closest line before `at`, which starts a line, that holds something.
pub(super) fn line_before(s: &[u16], at: usize) -> Option<Range<usize>> {
    let last = s[..at].iter().rposition(|&u| !space(u))?;
    Some(line_start(s, last)..line_end(s, last))
}
/// The closest line after the one that `at` ends.
pub(super) fn line_after(s: &[u16], at: usize) -> Option<Range<usize>> {
    let from = line_end(s, at);
    let first = from + s[from..].iter().position(|&u| !space(u))?;
    Some(line_start(s, first)..line_end(s, first))
}
/// `:::name`, which opens a container.
pub(super) fn opens(line: &str) -> bool {
    let rest = line.trim_start().trim_start_matches(':');
    line.trim_start().starts_with(":::") && rest.starts_with(|c: char| c.is_alphabetic())
}
/// `:::`, which closes one.
pub(super) fn closes(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 3 && line.bytes().all(|b| b == b':')
}
/// The fence of a listing.
pub(super) fn fence(line: &str) -> Option<&str> {
    let line = line.trim();
    ["```", "~~~"].into_iter().find(|f| line.starts_with(f))
}

/// The marker that opens a list item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub indent: String,
    pub bullet: Option<char>,
    pub number: u64,
    pub end: char,
    /// Its length, with the spaces before and after.
    pub len: usize,
}
impl Item {
    pub fn of(line: &str) -> Option<Self> {
        let rest = line.trim_start_matches([' ', '\t']);
        let indent = line[..line.len() - rest.len()].to_owned();
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (bullet, number, mark) = if digits == 0 {
            (Some(rest.chars().next().filter(|c| matches!(c, '-' | '*' | '+'))?), 0, 1)
        } else {
            (None, rest[..digits].parse().ok()?, digits + 1)
        };
        let end =
            if bullet.is_some() { ' ' } else { rest[digits..].chars().next().filter(|c| matches!(c, '.' | ')'))? };
        let after = &rest[mark..];
        let spaces = after.len() - after.trim_start_matches([' ', '\t']).len();
        (spaces > 0).then(|| Self { len: indent.len() + mark + spaces, indent, bullet, number, end })
    }
    pub fn mark(&self, more: u64) -> String {
        match self.bullet {
            Some(c) => format!("{}{c} ", self.indent),
            None => format!("{}{}{} ", self.indent, self.number + more, self.end),
        }
    }
}
/// The length of the markers that open a block: of a heading, an item or a
/// quotation.
pub(super) fn marker(line: &str) -> usize {
    if let Some(item) = Item::of(line) {
        return item.len;
    }
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    if (1..=6).contains(&level) && rest.starts_with([' ', '\t']) {
        return line.len() - rest.trim_start_matches([' ', '\t']).len();
    }
    let quote = line.trim_start_matches([' ', '\t']);
    if let Some(rest) = quote.strip_prefix('>') {
        return line.len() - rest.strip_prefix([' ', '\t']).unwrap_or(rest).len();
    }
    0
}
/// Whether a line holds only markers.
pub(super) fn markers(mut line: &str) -> bool {
    loop {
        line = line.trim_start_matches([' ', '\t']);
        if line.is_empty() {
            return true;
        }
        let n = marker(&format!("{line} "));
        if n == 0 {
            return false;
        }
        line = &line[n.min(line.len())..];
    }
}
/// `[^id]: `, which opens the text of a note. Gives `[^id]`.
pub(super) fn label(line: &str) -> Option<&str> {
    let (id, rest) = line.strip_prefix("[^")?.split_once("]:")?;
    (!id.is_empty() && !id.contains(']') && rest.trim().is_empty()).then(|| &line[..id.len() + 3])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markers_are_told_from_text() {
        for (line, n) in [("- a", 2), ("  12. a", 6), ("## a", 3), ("> a", 2), ("-a", 0), ("1.a", 0), ("#a", 0)] {
            assert_eq!(marker(line), n, "{line}");
        }
        for line in ["", "- ", "> > ", "> - ", "# ", "  1. "] {
            assert!(markers(line), "{line:?}");
        }
        assert!(!markers("a - ") && !markers("**"));
        assert_eq!(Item::of("  9) a").unwrap().mark(1), "  10) ");
        assert_eq!(label("[^a]: "), Some("[^a]"));
        assert!(label("x[^a]: ").is_none() && label("[^a]").is_none());
        assert!(opens(" :::box{a=1}") && !opens(":::") && closes("::::") && !closes(":::a"));
    }
}
