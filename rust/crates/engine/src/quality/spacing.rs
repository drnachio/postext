//! Lines whose characters cannot take the space that was asked for.
use crate::{Snapshot, SourceRange, vdt::Role};
use std::{collections::BTreeSet, sync::Arc};

/// What happens to the space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpacingConcern {
    /// A justified line of ideographs needs more space between them than the
    /// settings allow, and is set short of the measure.
    LooseLine,
    /// A style puts space between letters that join, which are set without it.
    JoinedLetters,
}

impl SpacingConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(self) -> &'static str {
        match self {
            Self::LooseLine => "cjkLooseLine",
            Self::JoinedLetters => "joiningScriptLetterSpacing",
        }
    }
}

/// A line, or the first one of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpacingNotice {
    /// What happens.
    pub concern: SpacingConcern,
    /// The words of the line.
    pub text: Arc<str>,
    /// The line, or the part of the paragraph on its first page.
    pub source: Option<SourceRange>,
    /// Zero-based physical page.
    pub page: usize,
}

impl Snapshot {
    /// Loose lines of ideographs in the order of the pages, then the
    /// paragraphs of joined letters with a letter spacing of their style.
    pub fn spacing_notices(&self) -> Vec<SpacingNotice> {
        let mut out = vec![];
        let mut joined = vec![];
        let mut seen = BTreeSet::new();
        for page in self.pages() {
            for (at, f) in page.fragments.iter().enumerate() {
                if f.object.is_some() || f.callout.is_some() {
                    continue;
                }
                // A title drawn by its design still has its own lines.
                let lines = page.heading_band(at).map_or(&f.lines, |b| &b.ordinary);
                let own = || lines.iter().filter(|l| l.role.is_text());
                out.extend(own().filter(|l| l.line.cjk_loose).map(|l| SpacingNotice {
                    concern: SpacingConcern::LooseLine,
                    text: self.exchange_line_text(f, l).into(),
                    source: self.exchange_line_source(f, l),
                    page: page.index,
                }));
                let authored = f.generated.is_none() && f.first_line == 0 && !matches!(f.role, Role::Note(_));
                let tracked = authored && self.paragraph_style(f.block).is_some_and(|s| s.text.tracking != 0.);
                if !tracked || self.block(f.block).is_none_or(|b| b.verse) || !seen.insert(f.block) {
                    continue;
                }
                let joins = |s: &str| s.chars().any(postext_measure::rich::tokenize::joins_letters);
                if self.resolved_text(f.block).is_some_and(|t| joins(&t.value)) {
                    joined.push(SpacingNotice {
                        concern: SpacingConcern::JoinedLetters,
                        text: own().next().map_or_else(Arc::default, |l| self.exchange_line_text(f, l).into()),
                        source: if f.last { self.source(f.block) } else { self.piece_source(f) },
                        page: page.index,
                    });
                }
            }
        }
        out.extend(joined);
        out
    }
}
