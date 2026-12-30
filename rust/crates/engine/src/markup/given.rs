//! The places where a paragraph says that its lines end: `{breaks="28,61-"}`.
use super::{
    Text,
    edges::{self, space},
};
use postext_parse::attrs::parse_attr_blob_strict;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ending {
    /// UTF-16 offset in the words of the paragraph.
    at: usize,
    hyphen: bool,
    hash: Option<u32>,
}

/// The endings of a paragraph, and where its words end in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    endings: Box<[Ending]>,
    pub end: usize,
}

/// A line that ends where the paragraph says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub units: Range<usize>,
    /// Where the next line starts.
    pub next: usize,
    /// The line cuts a word, and a hyphen is printed there.
    pub hyphen: bool,
}

fn ending(entry: &str) -> Option<Ending> {
    let (place, hash) = match entry.split_once(':') {
        Some((place, hash)) => (place, Some(hash)),
        None => (entry, None),
    };
    let hash = match hash {
        Some(h) if !(4..=8).contains(&h.len()) || !h.bytes().all(|b| b.is_ascii_hexdigit()) => return None,
        // The hash of a line has six digits. No line has one of another length.
        Some(h) if h.len() != 6 => Some(u32::MAX),
        Some(h) => Some(u32::from_str_radix(h, 16).ok()?),
        None => None,
    };
    let (digits, hyphen) = place.strip_suffix('-').map_or((place, false), |p| (p, true));
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let at = digits.parse::<u64>().ok().filter(|&n| n > 0 && n < 1 << 53)?;
    Some(Ending { at: usize::try_from(at).unwrap_or(usize::MAX), hyphen, hash })
}

impl Given {
    /// Programmatic breaks use the same positions and line hash checks
    /// as the inline notation. Ignore invalidated lines from the first
    /// mismatch onwards.
    pub(crate) fn from_offsets<'a>(
        input: impl Iterator<Item = (usize, bool, Option<&'a str>)>,
        end: usize,
    ) -> Option<Self> {
        let endings: Box<[_]> = input
            .map(|(at, hyphen, hash)| Ending {
                at,
                hyphen,
                hash: hash
                    .map(|h| if h.len() == 6 { u32::from_str_radix(h, 16).unwrap_or(u32::MAX) } else { u32::MAX }),
            })
            .collect();
        (!endings.is_empty()).then_some(Self { endings, end })
    }
}

fn endings(value: &str) -> Option<Box<[Ending]>> {
    let entries = value.split(',').map(edges::trim).filter(|s| !s.is_empty());
    entries.map(ending).collect::<Option<Box<[_]>>>().filter(|all| !all.is_empty())
}

/// The words of a paragraph, the value of the attribute that ends it, and
/// what it says. The block starts `offset` units into its source.
pub(super) fn split(raw: &str, offset: usize) -> Option<(&str, &str, Given)> {
    let start = raw.trim_end_matches(space).strip_suffix('}')?;
    let (words, blob) = start.rsplit_once('{')?;
    if blob.contains(['}', '\n', '\r']) || !blob.contains("breaks") {
        return None;
    }
    let mut tokens = vec![];
    if !parse_attr_blob_strict(blob, &mut tokens) {
        return None;
    }
    let first = tokens.iter().find(|t| !t.is_id_shorthand && &blob[t.key_start..t.key_end] == "breaks")?;
    let value = first.has_value.then(|| &blob[first.val_start..first.val_end])?;
    let endings = endings(value)?;
    // A line with nothing but the attribute says it of the lines above.
    if !words.is_empty() && !words.ends_with(space) {
        return None;
    }
    let words = words.trim_end_matches(space);
    Some((words, value, Given { endings, end: offset + super::inline::units(words) }))
}

/// The six digits that a converter writes for a line, FNV-1a of its units.
fn hash(units: &[u16]) -> u32 {
    let step = |h: u32, &u: &u16| (h ^ u32::from(u)).wrapping_mul(0x0100_0193);
    units.iter().fold(0x811c_9dc5, step) & 0xff_ffff
}

/// Whether a line may end between two units of the words.
fn divides(before: u16, after: u16, hyphen: bool) -> bool {
    use postext_measure::cjk::classes::is_cjk_code_point;
    let letter = |u: u16| char::from_u32(u32::from(u));
    let blank = |u: u16| letter(u).is_some_and(space);
    // The two halves of one character.
    if (0xd800..0xdc00).contains(&before) && (0xdc00..0xe000).contains(&after) {
        return false;
    }
    if hyphen {
        return !blank(before) && !blank(after);
    }
    let cjk = |u: u16| is_cjk_code_point(u32::from(u), false);
    blank(after)
        || matches!(letter(before), Some('-' | '/' | '\u{2010}' | '\u{2013}' | '\u{2014}'))
        || cjk(before)
        || cjk(after)
}

impl Text {
    pub(crate) fn is_given(&self) -> bool {
        self.given.is_some()
    }

    /// The lines that still fit the words, from the first one on. The rest
    /// of the paragraph is divided as any other. A forced break in the words
    /// leaves none.
    pub(crate) fn kept_lines(&self) -> Vec<Kept> {
        let mut out = vec![];
        let Some(given) = &self.given else { return out };
        if self.value.contains(['\u{2028}', '\u{2029}', '\n']) {
            return out;
        }
        let units: Vec<u16> = self.value.encode_utf16().collect();
        let mut start = 0;
        for &Ending { at, hyphen, hash: known } in &given.endings {
            if at <= start
                || at > units.len()
                || hyphen && at == units.len()
                || known.is_some_and(|h| h != hash(&units[start..at]))
                || at < units.len() && !divides(units[at - 1], units[at], hyphen)
            {
                break;
            }
            let next = at + usize::from(!hyphen && units.get(at) == Some(&0x20));
            out.push(Kept { units: start..at, next, hyphen });
            start = next;
        }
        out
    }

    /// The lines still to set, counted from the unit where the first of them
    /// starts.
    pub(super) fn given_from(&self, start: usize) -> Option<Given> {
        let end = self.given.as_deref()?.end;
        let mut kept = self.kept_lines();
        kept.retain(|line| line.units.start >= start);
        if kept.first().is_some_and(|line| line.units.start != start) {
            kept.clear();
        }
        let endings = kept.iter().map(|l| Ending { at: l.units.end - start, hyphen: l.hyphen, hash: None }).collect();
        Some(Given { endings, end })
    }

    /// The words with no given line. They are still set as formatted text.
    pub(crate) fn unpinned(&self) -> Self {
        let given = self.given.as_deref().map(|g| Given { endings: Box::default(), end: g.end }.into());
        Self { given, ..self.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn lines(words: &str, value: &str) -> Vec<(usize, usize, bool)> {
        let given = endings(value).map(|endings| Arc::new(Given { endings, end: 0 }));
        let text = Text { given, ..Text::plain(words, 0) };
        text.kept_lines().into_iter().map(|l| (l.units.start, l.units.end, l.hyphen)).collect()
    }

    #[test]
    fn the_hash_is_the_one_of_1x() {
        // `lineBreakHash` of 1.x.
        for (words, known) in [("First line stays pinned here.", HASHES[0]), ("é 🚣", HASHES[1]), ("", HASHES[2])] {
            assert_eq!(format!("{:06x}", hash(&words.encode_utf16().collect::<Vec<_>>())), known, "{words}");
        }
    }
    const HASHES: [&str; 3] = ["9c91c3", "45de60", "1c9dc5"];

    #[test]
    fn a_value_is_read_whole_or_not_at_all() {
        for bad in
            ["", ",", "0", "-3", "+3", "3.5", "3,x", "3--", "3:abc", "3:123456789", "3:12g4", "3 4", "9007199254740992"]
        {
            assert_eq!(endings(bad), None, "{bad}");
        }
        assert_eq!(endings(" 3 ,, 5-:00aBcD").unwrap().len(), 2);
    }

    #[test]
    fn a_line_ends_only_where_the_words_allow_it() {
        assert_eq!(lines("one two-three", "3,8,13"), [(0, 3, false), (4, 8, false), (8, 13, false)]);
        assert_eq!(lines("one two", "2,3"), []);
        assert_eq!(lines("one two", "2-,3"), [(0, 2, true), (2, 3, false)]);
        assert_eq!(lines("one two", "3-"), []);
        assert_eq!(lines("one two", "7-"), []);
        assert_eq!(lines("one two", "3,3"), [(0, 3, false)]);
        assert_eq!(lines("one two", "9"), []);
        assert_eq!(lines("one\u{2028}two", "3"), []);
        // Half a character, and a character of two halves.
        assert_eq!(lines("a🚣b", "2-"), []);
        assert_eq!(lines("a🚣b", "3-"), [(0, 3, true)]);
        assert_eq!(lines("漢字", "1"), [(0, 1, false)]);
    }

    #[test]
    fn only_the_end_of_a_paragraph_is_read() {
        let read = |raw| split(raw, 0).map(|(words, value, _)| (words, value));
        assert_eq!(read("a b {breaks=\"1\"} "), Some(("a b", "1")));
        assert_eq!(read("a\n{breaks=1 id=x}"), Some(("a", "1")));
        for raw in [
            "a{breaks=1}",
            "a {breaks=1} b",
            "a {breaks}",
            "a {.x breaks=1}",
            "a {breaks=x}",
            "a {breaks=\"\" breaks=1}",
        ] {
            assert_eq!(read(raw), None, "{raw}");
        }
    }
}
