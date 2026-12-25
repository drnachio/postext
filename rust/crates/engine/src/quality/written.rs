//! Markdown forms that the book sets in another way, and code listings
//! whose numbered marks and explanations do not agree.
use crate::markup::{ListKind, link_definitions, link_label, section_break};
use crate::{Block, BlockId, BlockKind, CancellationToken, Offset, Result, Snapshot, SourceRange};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What was read in the manuscript.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Written {
    /// A thematic break, set as a section break.
    SectionBreak,
    /// An address in angle brackets, set as a link.
    Autolink,
    /// A link that names its address elsewhere, set as a link.
    ReferenceLink,
    /// An image within a text, which the book leaves as it is written, by
    /// its address.
    InlineImage(Arc<str>),
    /// A mark of a listing without an item in the list after it.
    MarkWithoutItem(u64),
    /// An item of the list after a listing that explains no mark.
    ItemWithoutMark(u64),
    /// A listing with marks and no ordered list right after it.
    MarksWithoutList,
    /// A listing that mixes automatic marks with numbered ones.
    MixedMarks,
    /// A mark that comes after a higher number.
    MarkOutOfOrder(u64),
    /// A mark asked for past the last line of its listing.
    MarkPastEnd(u64),
}

impl Written {
    /// The name of a listing problem in the 1.x report. `None` for a
    /// converted form, which is information and no problem.
    pub fn problem(&self) -> Option<&'static str> {
        Some(match self {
            Self::SectionBreak | Self::Autolink | Self::ReferenceLink | Self::InlineImage(_) => return None,
            Self::MarkWithoutItem(_) => "missingItem",
            Self::ItemWithoutMark(_) => "orphanItem",
            Self::MarksWithoutList => "noList",
            Self::MixedMarks => "mixedNumbering",
            Self::MarkOutOfOrder(_) => "outOfOrder",
            Self::MarkPastEnd(_) => "lineOutOfRange",
        })
    }
}

/// One form of the manuscript to know about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenNotice {
    /// What was read.
    pub form: Written,
    /// Language of the listing.
    pub language: Option<Arc<str>>,
    /// The mark, or the whole listing.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
}

/// The text with its inline code replaced by spaces, byte for byte.
fn without_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let run = rest.len() - rest.trim_start_matches('`').len();
        // A run that nothing closes is read again with one mark less.
        let closed = (1..=run).rev().find_map(|n| Some(rest[n..].find(&rest[..n])? + 2 * n));
        let end = closed.unwrap_or(run);
        if closed.is_some() {
            out.extend(std::iter::repeat_n(' ', end));
        } else {
            out.push_str(&rest[..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The bracket that closes the one at the start of the text.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut escaped = false;
    for (at, c) in text.bytes().enumerate() {
        match c {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'[' => depth += 1,
            b']' if depth == 1 => return Some(at),
            b']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The length of an address in angle brackets.
fn autolink(text: &str) -> Option<usize> {
    let end = text.find(['>', ' ', '\n', '\t', '\r']).filter(|at| text[*at..].starts_with('>'))?;
    let inner = text.get(1..end).filter(|s| !s.contains('<'))?;
    let scheme = inner.split_once(':').is_some_and(|(scheme, _)| {
        (2..=32).contains(&scheme.len())
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    });
    let mail = || {
        inner.split_once('@').is_some_and(|(user, host)| {
            !user.is_empty()
                && user.bytes().all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b))
                && host.split('.').all(|part| {
                    (1..=63).contains(&part.len())
                        && !part.starts_with('-')
                        && !part.ends_with('-')
                        && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        })
    };
    (scheme || mail()).then_some(end + 1)
}

/// The links of a text written in the two forms that name no address
/// beside their words, as byte ranges.
fn links(text: &str, defined: &dyn Fn(&str) -> bool, mut found: impl FnMut(Written, std::ops::Range<usize>)) {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let next = match bytes[at] {
            b'\\' => 2,
            b'<' => autolink(&text[at..]).map_or(1, |length| {
                found(Written::Autolink, at..at + length);
                length
            }),
            b'[' => {
                let before = at.checked_sub(1).map(|i| bytes[i]);
                let after = &text[at + 1..];
                let other = matches!(before, Some(b':' | b'!' | b']')) || after.starts_with(['^', '@', '[']);
                if other || after.starts_with("-@") {
                    1
                } else {
                    reference(&text[at..], defined).map_or(1, |(length, link)| {
                        if link {
                            found(Written::ReferenceLink, at..at + length);
                        }
                        length
                    })
                }
            }
            _ => 1,
        };
        at += next;
    }
}

/// The images within a text with their addresses, as byte ranges.
fn images(text: &str, mut found: impl FnMut(Written, std::ops::Range<usize>)) {
    let mut at = 0;
    while let Some(n) = text[at..].find("![") {
        let start = at + n;
        at = start + 2;
        let Some((address, length)) = inline_image(&text[start..]) else { continue };
        if !text[..start].ends_with('\\') {
            found(Written::InlineImage(address.into()), start..start + length);
        }
        at = start + length;
    }
}

fn inline_image(text: &str) -> Option<(&str, usize)> {
    let words = &text[2..];
    let mut escaped = false;
    let close = words.find(|c| {
        let found = c == ']' && !escaped;
        escaped = c == '\\' && !escaped;
        found
    })?;
    let rest = words[close + 1..].strip_prefix('(')?.trim_start();
    let rest = rest.strip_prefix('<').unwrap_or(rest);
    let end = rest.find(|c: char| matches!(c, ')' | '>') || c.is_whitespace())?;
    let (address, tail) = rest.split_at(end);
    let tail = tail.strip_prefix('>').unwrap_or(tail);
    let mut last = tail.trim_start();
    if last.len() < tail.len()
        && let Some(quote) = last.chars().next().filter(|c| matches!(c, '"' | '\''))
    {
        last = last[1..].split_once(quote)?.1.trim_start();
    }
    Some((address, text.len() - last.strip_prefix(')')?.len()))
}

/// How much of the text the brackets at its start take, and whether they
/// make a link with a declared label.
fn reference(text: &str, defined: &dyn Fn(&str) -> bool) -> Option<(usize, bool)> {
    let close = closing(text)?;
    let label = &text[1..close];
    let rest = &text[close + 1..];
    if rest.starts_with(['(', '{']) {
        return Some((close + 1, false));
    }
    let blank = label.trim().is_empty();
    if rest.starts_with('[') {
        let end = closing(rest)?;
        let name = Some(&rest[1..end]).filter(|name| !name.is_empty()).unwrap_or(label);
        return Some((close + end + 2, !blank && defined(name)));
    }
    Some((close + 1, !blank && defined(label)))
}

struct Review<'a> {
    book: &'a Snapshot,
    out: Vec<WrittenNotice>,
}

impl Review<'_> {
    fn push(&mut self, form: Written, id: BlockId, source: SourceRange, language: Option<&str>) {
        let page = self.book.page_with(id, source.start.utf16);
        let language = language.filter(|name| !name.is_empty()).map(Arc::from);
        self.out.push(WrittenNotice { form, language, source, page });
    }

    /// Marks of a listing against the list that follows it.
    fn listing<'b>(&mut self, id: BlockId, listing: &Block, after: impl Iterator<Item = &'b Block>) {
        let (BlockKind::Code(language), Some(model)) = (&listing.kind, listing.model.as_deref()) else { return };
        let Some(source) = self.book.source(id) else { return };
        let mut found = vec![];
        for row in model["calloutProblems"].as_array().into_iter().flatten() {
            let n = row["value"].as_u64().unwrap_or(0);
            found.push(match row["problem"].as_str() {
                Some("outOfOrder") => Written::MarkOutOfOrder(n),
                Some("lineOutOfRange") => Written::MarkPastEnd(n),
                _ => Written::MixedMarks,
            });
        }
        let marks = model["callouts"].as_array().into_iter().flatten();
        let mut numbers = vec![];
        for n in marks.flat_map(|m| m["numbers"].as_array().into_iter().flatten().filter_map(Value::as_u64)) {
            if !numbers.contains(&n) {
                numbers.push(n);
            }
        }
        if !numbers.is_empty() {
            let mut explained = BTreeSet::new();
            let mut list = false;
            for item in after {
                match item.kind {
                    BlockKind::ListItem(_, depth, _) if list && depth > 1 => {}
                    BlockKind::ListItem(ListKind::Ordered, 1, start) => {
                        list = true;
                        let n = start.map_or(explained.len() as u64 + 1, u64::from);
                        if !numbers.contains(&n) {
                            found.push(Written::ItemWithoutMark(n));
                        }
                        explained.insert(n);
                    }
                    _ => break,
                }
            }
            if list {
                let missing = numbers.iter().filter(|n| !explained.contains(n));
                found.extend(missing.map(|n| Written::MarkWithoutItem(*n)));
            } else {
                found.push(Written::MarksWithoutList);
            }
        }
        for form in found {
            self.push(form, id, source, Some(language));
        }
    }
}

impl Snapshot {
    /// Markdown set in another form than it is written, and listings whose
    /// marks do not match their explanation, in the order of the text.
    pub fn written_notices(&self) -> Vec<WrittenNotice> {
        self.written_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::written_notices].
    pub fn written_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<WrittenNotice>> {
        let mut review = Review { book: self, out: vec![] };
        let converted = self.document().config()["markdown"]["compat"] != "none";
        for (chapter, c) in self.chapters.iter().enumerate() {
            let Some(ch) = self.document().chapter(chapter) else { continue };
            // Labels are declared anywhere in the chapter. Most have none.
            let labels = std::cell::OnceCell::new();
            let declared = |name: &str| {
                let read =
                    || ch.source.slice(0..ch.source.len().utf8).map(|text| link_definitions(&text)).unwrap_or_default();
                labels.get_or_init(read).contains_key(&link_label(name))
            };
            for (index, b) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                let id = BlockId { chapter, index };
                if section_break::stands(b) {
                    if let Some(source) = self.source(id).filter(|_| converted) {
                        review.push(Written::SectionBreak, id, source, None);
                    }
                    continue;
                }
                match b.kind {
                    BlockKind::Code(_) => {
                        review.listing(id, b, c.parsed.blocks().skip(index + 1));
                    }
                    BlockKind::Paragraph | BlockKind::Heading(..) | BlockKind::ListItem(..) | BlockKind::Quote
                        if converted =>
                    {
                        let Some(range) = c.parsed.range(index) else { continue };
                        let raw = ch.source.slice(range.bytes())?;
                        if !raw.contains(['<', '[']) {
                            continue;
                        }
                        // The bytes keep their places. The units do not.
                        let text = without_code(&raw);
                        let mut tell = |form, part: std::ops::Range<usize>| {
                            let start = range.start + Offset::len_of(&raw[..part.start]);
                            let end = start + Offset::len_of(&raw[part]);
                            review.push(form, id, SourceRange { chapter, start, end }, None);
                        };
                        links(&text, &declared, &mut tell);
                        images(&text, tell);
                    }
                    _ => {}
                }
            }
        }
        Ok(review.out)
    }
}

#[cfg(test)]
mod tests {
    use super::{Written, links, without_code};

    fn found(text: &str) -> Vec<(Written, &str)> {
        let mut out = vec![];
        links(text, &|name| name.eq_ignore_ascii_case("site"), |form, range| out.push((form, &text[range])));
        out
    }

    #[test]
    fn addresses_in_brackets_are_links() {
        assert_eq!(found("see <https://a.test/x> now"), [(Written::Autolink, "<https://a.test/x>")]);
        assert_eq!(found("<me@a.test>"), [(Written::Autolink, "<me@a.test>")]);
        assert_eq!(found("a < b > c <b> \\<https://a.test>"), []);
    }

    #[test]
    fn a_reference_needs_its_label() {
        assert_eq!(
            found("[Site] and [the page][site]"),
            [(Written::ReferenceLink, "[Site]"), (Written::ReferenceLink, "[the page][site]")]
        );
        assert_eq!(found("[site](x) [other] :[site] [^site] [site][other]"), []);
    }

    #[test]
    fn code_is_not_read() {
        assert_eq!(without_code("a `<b>` c"), "a       c");
        assert_eq!(without_code("a ``b` c"), "a   b` c");
    }
}
