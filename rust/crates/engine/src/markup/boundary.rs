//! Keep authored breaks independent of physical page starts.
use super::{Block, BlockId, BlockKind, ParsedChapter};
use std::sync::Arc;

/// A boundary in reading order. Its owner is the next content block
/// within this revision. A printed column can discard a leading gap,
/// while a reflowable reader can still use the authored line count.
///
/// Use [crate::Snapshot::source] on the returned block IDs to resolve
/// original UTF-8 and UTF-16 ranges, even after an earlier text edit.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AuthoredBoundary {
    /// Logical block following the directives.
    pub owner: BlockId,
    /// Sum of the effective spaces, in lines. Can be fractional.
    pub space_lines: f64,
    breaks: usize,
    // Page and column breaks discard pending spaces. All remaining
    // page breaks therefore precede all remaining space directives.
    sources: Box<[usize]>,
}

impl AuthoredBoundary {
    /// True for at least one explicit page break. Physical pagination
    /// and column breaks alone never set this flag.
    pub fn page_break(&self) -> bool {
        self.breaks != 0
    }

    /// The page breaks that coalesced here, in source order.
    pub fn page_breaks(&self) -> impl ExactSizeIterator<Item = BlockId> + '_ {
        self.sources[..self.breaks].iter().map(|&index| BlockId { chapter: self.owner.chapter, index })
    }

    /// The surviving space directives, in source order. The sum uses
    /// the same bounds and fallback as the physical layout.
    pub fn spaces(&self) -> impl ExactSizeIterator<Item = BlockId> + '_ {
        self.sources[self.breaks..].iter().map(|&index| BlockId { chapter: self.owner.chapter, index })
    }
}

pub(super) type Index = Option<Arc<[AuthoredBoundary]>>;

#[derive(Default)]
pub(super) struct Collector {
    entries: Vec<AuthoredBoundary>,
    seen: bool,
    pending: Vec<usize>,
    breaks: usize,
    lines: f64,
}

impl Collector {
    fn clear_spaces(&mut self) {
        self.pending.truncate(self.breaks);
        self.lines = 0.;
    }

    pub fn push(&mut self, chapter: usize, index: usize, b: &Block) {
        match &b.kind {
            BlockKind::Directive(name) => {
                if !self.seen {
                    return;
                }
                match name.as_ref() {
                    "space" => {
                        self.lines += super::space::lines(b.attrs.get("lines").map(String::as_str));
                        self.pending.push(index);
                    }
                    "pagebreak" => {
                        self.clear_spaces();
                        self.pending.push(index);
                        self.breaks += 1;
                    }
                    "columnbreak" => self.clear_spaces(),
                    _ => (),
                }
            }
            BlockKind::Begin(name) | BlockKind::End(name) => {
                if name.as_ref() == "part" {
                    self.breaks = 0;
                    self.clear_spaces();
                }
            }
            _ => {
                self.seen = true;
                if !self.pending.is_empty() {
                    self.entries.push(AuthoredBoundary {
                        owner: BlockId { chapter, index },
                        space_lines: std::mem::take(&mut self.lines),
                        breaks: std::mem::take(&mut self.breaks),
                        sources: std::mem::take(&mut self.pending).into_boxed_slice(),
                    });
                }
            }
        }
    }

    pub fn finish(self) -> Index {
        (!self.entries.is_empty()).then(|| self.entries.into())
    }
}

impl ParsedChapter {
    /// Authored boundaries in source order. Leading and trailing
    /// directives with no content on one side have no owner here.
    pub fn authored_boundaries(&self) -> &[AuthoredBoundary] {
        self.boundaries.as_deref().unwrap_or_default()
    }

    /// Effective boundary immediately before a logical block. Lookup
    /// is logarithmic in the number of authored boundaries.
    pub fn boundary_before(&self, index: usize) -> Option<&AuthoredBoundary> {
        let entries = self.boundaries.as_deref()?;
        entries.binary_search_by_key(&index, |entry| entry.owner.index).ok().map(|i| &entries[i])
    }
}
