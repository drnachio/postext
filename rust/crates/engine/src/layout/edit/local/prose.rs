//! Plain words written in a block that also has references, citations,
//! notes or an item's mark. The rest of the publication reads those from the
//! structure of the block, so an edit that keeps the structure leaves every
//! number, every destination and every other block as they were.
use super::Measured;
use crate::{Block, BlockKind, Inline, Paragraph, markup::Text, source::byte_of};
use std::{collections::BTreeMap, ops::Range};

/// A block whose reading does not depend on the rest of its chapter.
pub(super) struct Prose<'a> {
    old: &'a Block,
    alone: Block,
    /// What each reference prints, by span.
    changes: BTreeMap<usize, String>,
}

/// The parts of the source that are more than words, in UTF-16 units.
fn marked(block: &Block) -> Option<Vec<Range<usize>>> {
    let mut out = vec![];
    for span in block.text.spans.iter() {
        let range = match &span.role {
            Inline::Text => continue,
            Inline::Link(href) => {
                let label = block.text.original_range(span.range.clone())?;
                label.start.checked_sub(1)?..label.end + 3 + href.encode_utf16().count()
            }
            // The base and its readings are divided by the same marks.
            Inline::Ruby(..) => return None,
            _ => span.replacement.clone().or_else(|| block.text.original_range(span.range.clone()))?,
        };
        out.push(range);
    }
    Some(out)
}

/// Words, spaces and the stops of a sentence. Any other sign can open or
/// close markup, here or in combination with what is already written.
pub(super) fn words(text: &str) -> bool {
    text.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | ';' | '\'' | '’' | '،' | '、' | '。' | '，'))
}

fn plain(text: &str) -> bool {
    !text.contains(['[', ']', '{', '}', '|', '`', '$', '\\', '~'])
}

fn numbered(role: &Inline) -> bool {
    matches!(role, Inline::Reference(_) | Inline::Footnote(_) | Inline::Citation(_))
}

/// The block that stands for `alone` in the chapter of `old`.
fn placed(alone: &Block, old: &Block) -> Block {
    Block { kind: old.kind.clone(), language: old.language.clone(), direction: old.direction.clone(), ..alone.clone() }
}

fn structure(a: &Block, b: &Block) -> bool {
    a.kind == b.kind
        && a.language == b.language
        && a.direction == b.direction
        && a.text.label == b.text.label
        && a.text.spans.len() == b.text.spans.len()
        && a.text.spans.iter().zip(b.text.spans.iter()).all(|(a, b)| {
            let plain = a.role == Inline::Text;
            a.role == b.role
                && a.marks == b.marks
                && a.attrs == b.attrs
                && a.replacement.is_some() == b.replacement.is_some()
                && (plain || a.range.len() == b.range.len())
        })
}

pub(super) fn admits(block: &Block) -> bool {
    matches!(block.kind, BlockKind::Paragraph | BlockKind::ListItem(..))
        && block.attrs.is_empty()
        && block.annotations.is_empty()
        && block.footnote.is_none()
        && block.figure.is_none()
        && block.model.is_none()
        && !block.continues
        && !block.verse
}

impl<'a> Prose<'a> {
    /// `alone` is the block read outside its chapter, and `at` the place of
    /// the edit in `raw`, its source.
    pub fn new(old: &'a Block, alone: Block, record: &Measured, raw: &str, at: Range<usize>) -> Option<Self> {
        if !admits(old) || placed(&alone, old) != *old {
            return None;
        }
        let start = raw.get(..at.start)?.encode_utf16().count();
        let end = start + raw.get(at.clone())?.encode_utf16().count();
        let mut from = 0;
        for part in marked(old)? {
            // A letter beside a sign can join it.
            if start <= part.end && end >= part.start {
                return None;
            }
            let (a, b) = (byte_of(raw, from)?, byte_of(raw, part.start.max(from))?);
            if !plain(raw.get(a..b)?) {
                return None;
            }
            from = from.max(part.end);
        }
        if !plain(raw.get(byte_of(raw, from)?..)?) {
            return None;
        }
        let mut changes = BTreeMap::new();
        if record.text != old.text {
            if record.text.spans.len() != old.text.spans.len() {
                return None;
            }
            for (i, ((span, _), (printed, value))) in old.text.runs().zip(record.text.runs()).enumerate() {
                match (&span.role, &printed.role) {
                    (role, _) if numbered(role) => drop(changes.insert(i, value.to_owned())),
                    (Inline::Math(a), Inline::Math(b)) if a != b => drop(changes.insert(i, b.to_string())),
                    _ => (),
                }
            }
        }
        let prose = Self { old, alone, changes };
        (prose.print(old) == record.text).then_some(prose)
    }

    /// The edited block in its chapter, when it keeps the structure.
    pub fn accept(&self, alone: &Block) -> Option<Block> {
        let new = (alone.kind == self.alone.kind && admits(alone)).then(|| placed(alone, self.old))?;
        structure(self.old, &new).then_some(new)
    }

    pub fn print(&self, block: &Block) -> Text {
        block.text.annotated("", &self.changes, None, None, None, None)
    }
}

/// Whether each reference stands on the same line in both settings. A note
/// goes to the foot of the column of its line, and a figure after it.
pub(super) fn anchored(old: (&Text, &Paragraph), new: (&Text, &Paragraph)) -> bool {
    let row = |p: &Paragraph, unit: usize| p.lines.iter().position(|l| unit < l.plain.end);
    old.0
        .spans
        .iter()
        .zip(new.0.spans.iter())
        .filter(|(a, _)| a.role != Inline::Text)
        .all(|(a, b)| row(old.1, a.range.start) == row(new.1, b.range.start))
}
