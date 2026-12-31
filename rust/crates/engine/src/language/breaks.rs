use super::Languages;
use crate::{Offset, Result};
use unicode_linebreak::{BreakOpportunity, linebreaks};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

/// Kind of a line-ending opportunity, before the choice of actual breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
    /// An optional break, including a dictionary word boundary.
    Allowed,
    /// A discretionary hyphen as supplied by the author.
    Hyphen,
    /// End of a hard line or the paragraph.
    Mandatory,
}

/// A possible line end in both native and host text units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Break {
    /// Position immediately following the sequence.
    pub at: Offset,
    /// Applicable rule.
    pub kind: BreakKind,
}

impl Languages {
    /// Unicode line break opportunities augmented by Southeast Asian word
    /// dictionaries. An extended grapheme is never cut in two. Language
    /// hyphenation and editorial composition constraints apply separately.
    pub fn line_breaks(&mut self, text: &str) -> Result<Vec<Break>> {
        let mut words =
            if text.chars().any(|c| matches!(c.script(), Script::Thai | Script::Lao | Script::Khmer | Script::Myanmar))
            {
                self.word_breaks(text)?
            } else {
                vec![]
            }
            .into_iter()
            .peekable();
        let mut allowed = linebreaks(text).peekable();
        let mut at = Offset::ZERO;
        let mut breaks = vec![];
        for cluster in text.graphemes(true) {
            at = at + Offset::len_of(cluster);
            while allowed.peek().is_some_and(|p| p.0 < at.utf8) {
                allowed.next();
            }
            while words.peek().is_some_and(|p| p.utf8 < at.utf8) {
                words.next();
            }
            let kind = if let Some((_, kind)) = allowed.next_if(|p| p.0 == at.utf8) {
                if kind == BreakOpportunity::Mandatory {
                    BreakKind::Mandatory
                } else if cluster.ends_with('\u{ad}') {
                    BreakKind::Hyphen
                } else {
                    BreakKind::Allowed
                }
            } else if words.next_if(|p| p.utf8 == at.utf8).is_some() {
                BreakKind::Allowed
            } else {
                continue;
            };
            // The script dictionary sees only the run after the space.
            // Keep the preceding word with its repetition mark across
            // that space as well. An authored line end takes precedence.
            if kind == BreakKind::Allowed
                && cluster == " "
                && text[at.utf8..].encode_utf16().next().is_some_and(postext_wordseg::is_repeat)
            {
                continue;
            }
            breaks.push(Break { at, kind });
        }
        Ok(breaks)
    }
}
