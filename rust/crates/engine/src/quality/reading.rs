use crate::{BlockId, BlockKind, CancellationToken, Result, Snapshot, SourceRange, vdt::Role};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

/// Kind of block placed between the two parts of a sentence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Interruption {
    /// An inset or callout.
    Box,
    /// An illustration.
    Figure,
    /// A table.
    Table,
    /// A gloss or margin note.
    MarginNote,
}

/// A possible discontinuity in a flowing edition or assistive reading order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadingOrderIssue {
    /// A heading bypasses one or more levels of the outline.
    HeadingSkip {
        /// Heading and its original offsets.
        source: SourceRange,
        /// Level of the preceding heading.
        from: u8,
        /// Authored level of this heading.
        to: u8,
        /// Authored heading text.
        text: String,
    },
    /// A non-prose block appears between two parts of one sentence.
    InterruptedParagraph {
        /// Position of the interrupting element or resuming paragraph.
        source: SourceRange,
        /// Kind of the first interrupting element.
        interruption: Interruption,
        /// Excerpt just before the interruption.
        before: String,
        /// Excerpt just after the interruption.
        after: String,
    },
}
impl ReadingOrderIssue {
    /// Original source range for navigation or annotation.
    pub fn source(&self) -> SourceRange {
        match self {
            Self::HeadingSkip { source, .. } | Self::InterruptedParagraph { source, .. } => *source,
        }
    }
}
fn ends(s: &str) -> bool {
    s.trim_end_matches(|c: char| c.is_whitespace() || "\"'”’»」』）)]\u{200f}\u{200e}".contains(c))
        .ends_with(|c| ".!?…:;。．！？؟۔।॥｡：；".contains(c))
}
fn continues(s: &str) -> bool {
    s.trim_start_matches(|c: char| c.is_whitespace() || "\"'“‘«「『（(".contains(c)).starts_with(|c: char| {
        ",;:)]、，；）".contains(c)
            || matches!(c.general_category(), GeneralCategory::LowercaseLetter | GeneralCategory::OtherLetter)
    })
}

/// Excerpts are bounded in UTF-16 while never splitting a Unicode scalar.
pub(super) fn excerpt(s: &str, tail: bool) -> (&str, bool) {
    let mut size = 0;
    if tail {
        for (i, c) in s.char_indices().rev() {
            size += c.len_utf16();
            if size > 40 {
                return (s[i + c.len_utf8()..].trim_start(), true);
            }
        }
    } else {
        for (i, c) in s.char_indices() {
            size += c.len_utf16();
            if size > 40 {
                return (s[..i].trim_end(), true);
            }
        }
    }
    (s, false)
}

#[derive(Default)]
struct Sentence<'a> {
    before: Option<&'a str>,
    gap: Option<(Interruption, Option<SourceRange>)>,
}
impl<'a> Sentence<'a> {
    fn insert(&mut self, what: Interruption, source: Option<SourceRange>) {
        if self.before.is_some() {
            self.gap.get_or_insert((what, source));
        }
    }
    fn prose(&mut self, text: &'a str, source: SourceRange, out: &mut Vec<ReadingOrderIssue>) {
        let text = text.trim();
        if let Some((interruption, at)) = self.gap.take()
            && let Some(previous) = self.before
            && continues(text)
        {
            let (before, b) = excerpt(previous, true);
            let (after, a) = excerpt(text, false);
            out.push(ReadingOrderIssue::InterruptedParagraph {
                source: at.unwrap_or(source),
                interruption,
                before: if b { format!("…{before}") } else { before.into() },
                after: if a { format!("{after}…") } else { after.into() },
            });
        }
        self.before = (!text.is_empty() && !ends(text)).then_some(text);
    }
}
impl Snapshot {
    /// Locate heading jumps and possible sentence interruptions. Chapter
    /// boundaries reset the heading stack and terminate pending sentences.
    /// Figure continuations and running furniture do not create new items.
    pub fn reading_order_issues(&self) -> Vec<ReadingOrderIssue> {
        self.reading_order_issues_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::reading_order_issues].
    pub fn reading_order_issues_with(&self, cancel: &CancellationToken) -> Result<Vec<ReadingOrderIssue>> {
        let mut out = vec![];
        for (chapter, c) in self.chapters.iter().enumerate() {
            let mut last = 0;
            let mut sentence = Sentence::default();
            let mut interruptions = vec![];
            let mut depth = 0usize;
            for (index, b) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                let id = BlockId { chapter, index };
                let Some(source) = c.parsed.range(index) else { continue };
                match &b.kind {
                    BlockKind::Begin(kind)
                        if matches!(kind.as_ref(), "callout" | "box" | "aside" | "margin" | "margin-note") =>
                    {
                        let kind =
                            if kind.starts_with("margin") { Interruption::MarginNote } else { Interruption::Box };
                        sentence.insert(kind, Some(source));
                        depth += 1;
                        continue;
                    }
                    BlockKind::End(kind)
                        if matches!(kind.as_ref(), "callout" | "box" | "aside" | "margin" | "margin-note") =>
                    {
                        depth = depth.saturating_sub(1);
                        continue;
                    }
                    _ => (),
                }
                if self.locations(id).is_empty() {
                    continue;
                }
                if let BlockKind::Heading(to) = b.kind {
                    if last > 0 && to > last + 1 && !b.attrs.contains_key("part") {
                        out.push(ReadingOrderIssue::HeadingSkip {
                            source,
                            from: last,
                            to,
                            text: b.text.value.to_string(),
                        });
                    }
                    last = to;
                }
                if depth != 0 {
                    continue;
                }
                if matches!(b.kind, BlockKind::Paragraph) && b.footnote.is_none() {
                    if b.verse {
                        // A poem closes what comes before it.
                        sentence = Sentence::default();
                    } else if b.attrs.contains_key("marginGloss") {
                        sentence.insert(Interruption::MarginNote, Some(source));
                    } else {
                        sentence.prose(&self.resolved_text(id).unwrap_or(&b.text).value, source, &mut interruptions);
                    }
                } else if !matches!(b.kind, BlockKind::Resource(_)) {
                    sentence = Sentence::default();
                }
                for loc in self.locations(id) {
                    let Some(f) = self.fragment(*loc) else { continue };
                    if f.object.is_none() || f.first_line != 0 {
                        continue;
                    }
                    let kind = if f.role == Role::Table { Interruption::Table } else { Interruption::Figure };
                    sentence.insert(kind, b.model.is_some().then_some(source));
                }
            }
            out.append(&mut interruptions);
        }
        Ok(out)
    }
}
