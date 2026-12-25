//! Static findings use a protected block range. Both endpoints move with
//! its first block. Line findings follow them in page and reading order.
//! Their source is derived from the current placed lines on demand.
use crate::{BlockId, Diagnostic, Offset, ParsedChapter, SourceRange};
use std::sync::{Arc, OnceLock};

/// Placement details for a `calloutOverflow` diagnostic. The owning
/// [Diagnostic] supplies the page and the full source of the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalloutOverflow {
    /// Zero-based flow column of the final fragment.
    pub column: usize,
    /// Depth beyond the available column in layout pixels, before snapping.
    pub overflow_px: f64,
}

#[derive(Clone, Debug, Default)]
struct Anchor {
    index: usize,
    original: Offset,
}

#[derive(Clone, Debug, Default)]
struct Index {
    original: Vec<Diagnostic>,
    anchors: Vec<Anchor>,
    // Sorted by first covered block. The second value is the greatest
    // exclusive end through this point in the chapter, including overlaps.
    protected: Vec<(BlockId, usize)>,
    pages: Vec<usize>,
    callouts: Vec<(usize, CalloutOverflow)>,
    // The configuration pass emits all clamped side shares as one run.
    first_side_issue: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Findings {
    index: Arc<Index>,
    resolved: Option<Arc<OnceLock<Vec<Diagnostic>>>>,
}

impl Findings {
    #[cfg(test)]
    fn new(original: Vec<Diagnostic>, chapters: &[Arc<ParsedChapter>]) -> Self {
        Self { index: Arc::new(Self::build(original, |i| chapters.get(i).map(AsRef::as_ref))), resolved: None }
    }
    fn build<'a>(original: Vec<Diagnostic>, chapter: impl Fn(usize) -> Option<&'a ParsedChapter>) -> Index {
        let mut protected = vec![];
        let mut pages = vec![];
        let mut anchors = Vec::with_capacity(original.len());
        let mut first_side_issue = original.len();
        for (i, d) in original.iter().enumerate() {
            if d.code == "sideColumnPercentClamped" {
                first_side_issue = first_side_issue.min(i);
            }
            if let Some(page) = d.page {
                pages.push(page);
            }
            let mut anchor = Anchor::default();
            if let Some(s) = d.source
                && let Some(chapter) = chapter(s.chapter)
            {
                anchor = index_span(chapter, s, &mut protected);
            }
            anchors.push(anchor);
        }
        protected.sort_unstable();
        let mut prev = None;
        let mut max = 0;
        for (start, end) in &mut protected {
            if prev != Some(start.chapter) {
                prev = Some(start.chapter);
                max = 0;
            }
            max = max.max(*end);
            *end = max;
        }
        pages.sort_unstable();
        pages.dedup();
        Index { original, anchors, protected, pages, callouts: Vec::new(), first_side_issue }
    }

    /// A newly appended sheet can add static page-only findings after
    /// the pre-existing running matter, before lazy line diagnostics.
    pub(crate) fn append_pages(&mut self, findings: Vec<Diagnostic>) {
        if findings.is_empty() {
            return;
        }
        let index = Arc::make_mut(&mut self.index);
        for d in findings {
            let page = d.page.expect("page finding");
            debug_assert!(d.source.is_none() && index.pages.last().is_none_or(|&p| p <= page));
            if index.pages.last() != Some(&page) {
                index.pages.push(page)
            }
            index.anchors.push(Anchor::default());
            index.original.push(d);
        }
        if self.resolved.is_some() {
            self.resolved = Some(Arc::default());
        }
    }

    pub(crate) fn covers(&self, id: BlockId) -> bool {
        let ranges = &self.index.protected;
        let n = ranges.partition_point(|(start, _)| *start <= id);
        n > 0 && ranges[n - 1].0.chapter == id.chapter && ranges[n - 1].1 > id.index
    }

    pub(crate) fn touches_tail(&self, start: BlockId, page: usize) -> bool {
        self.index.pages.last().is_some_and(|&last| last >= page)
            || self.index.protected.last().is_some_and(|(at, end)| at.chapter == start.chapter && *end > start.index)
    }

    pub(crate) fn on_page(&self, page: usize) -> bool {
        self.index.pages.binary_search(&page).is_ok()
    }

    // A changed line can replace an existing warning without changing
    // either its source length or the number of findings. Never use a
    // previously materialized slice in that case.
    pub(crate) fn for_revision(mut self, moved: bool, lines: usize) -> Self {
        self.reset(moved, lines);
        self
    }
    fn reset(&mut self, moved: bool, lines: usize) {
        self.resolved = (lines > 0 || (!self.index.original.is_empty() && (moved || self.resolved.is_some())))
            .then(|| Arc::new(OnceLock::new()));
    }
}

// Include both boundaries in the exclusion test. In the gap between
// blocks, anchor at the next block (possibly the end of the sequence).
// This moves a warning in the gap even if the previous block changed.
fn index_span(parsed: &ParsedChapter, s: SourceRange, protected: &mut Vec<(BlockId, usize)>) -> Anchor {
    let base = parsed.leading.utf8;
    let blocks = &parsed.blocks;
    let mut index = parsed.len();
    let mut original = blocks.extent();
    if let Some((i, start, block)) = blocks.locate(|_, end| base + end.utf8 >= s.start.utf8) {
        index = i;
        original = start;
        if base + start.utf8 + block.length.utf8 < s.start.utf8 {
            index += 1;
            original = blocks.prefix(index);
        }
    }
    if index < parsed.len() && base + original.utf8 <= s.end.utf8 {
        let end = blocks.locate(|_, end| base + end.utf8 > s.end.utf8).map_or(parsed.len(), |(i, _, _)| i + 1);
        protected.push((BlockId { chapter: s.chapter, index }, end));
    }
    Anchor { index, original }
}

#[derive(Clone, Copy)]
enum LineNotice {
    Spacing(f64),
    Number,
    JoiningWord,
    Division(crate::WordDivision),
}

type Placement<'a> = (crate::LineId, &'a super::Fragment, &'a super::PlacedLine, LineNotice);

impl super::Page {
    fn placement_findings(&self) -> impl Iterator<Item = Placement<'_>> {
        self.reading_fragments().flat_map(move |(fragment, f)| {
            let location = crate::Location { page: self.index, fragment };
            f.lines.iter().enumerate().flat_map(move |(line, placed)| {
                let l = &placed.line;
                let spacing = l.ragged_space_ratio.map(LineNotice::Spacing);
                let word = if l.number_overflow {
                    Some(LineNotice::Number)
                } else if l.word_overflow {
                    Some(LineNotice::JoiningWord)
                } else {
                    // Divisions in a generated figure label have no
                    // authored word to review. Keep them on the line,
                    // without attributing them to the caption source.
                    l.word_divided
                        .filter(|_| !(placed.role == super::LineRole::Caption && l.source.is_empty()))
                        .map(LineNotice::Division)
                };
                [spacing, word]
                    .into_iter()
                    .flatten()
                    .map(move |kind| (crate::LineId { location, line }, f, placed, kind))
            })
        })
    }

    /// One line address per placement finding, in the same order as
    /// [super::VisualDocument::diagnostic_line]. A line may have both a
    /// spacing and a word finding. This also covers resource fields.
    pub fn finding_lines(&self) -> impl Iterator<Item = (crate::LineId, &super::Fragment, &super::PlacedLine)> {
        self.placement_findings().map(|(id, f, line, _)| (id, f, line))
    }
}

impl super::VisualDocument {
    // Source and page corrections must precede the invalidation index.
    // Reuse the new document's unique allocation and borrow its chapters.
    pub(crate) fn attach_findings(&mut self, original: Vec<Diagnostic>, callouts: Vec<(usize, CalloutOverflow)>) {
        let mut index = Findings::build(original, |i| self.chapter(i));
        debug_assert!(callouts.windows(2).all(|p| p[0].0 < p[1].0));
        debug_assert!(callouts.iter().all(|&(i, _)| index.original[i].code == "calloutOverflow"));
        index.callouts = callouts;
        *Arc::make_mut(&mut self.diagnostics.index) = index;
        self.diagnostics.reset(false, self.pages.extent());
    }

    /// The findings of a range, in publication order.
    pub(crate) fn findings_in(&self, range: std::ops::Range<usize>) -> impl Iterator<Item = Diagnostic> {
        let original = &self.diagnostics.index.original;
        range.filter_map(|i| Some(self.resolve_finding(i, original.get(i)?.clone())))
    }

    /// Whether a chapter set again on `pages` has the findings that this
    /// snapshot holds for it. The first `kept` precede the layout.
    pub(crate) fn keeps_findings(
        &self,
        chapter: usize,
        pages: &std::ops::Range<usize>,
        kept: usize,
        found: &[Diagnostic],
    ) -> bool {
        let here = |d: &Diagnostic| match (d.source, d.page) {
            (Some(s), _) => s.chapter == chapter,
            (None, Some(page)) => pages.contains(&page),
            (None, None) => false,
        };
        let index = &self.diagnostics.index;
        let known = index.original.iter().enumerate().skip(kept).filter(|(_, d)| here(d));
        known.map(|(i, d)| self.resolve_finding(i, d.clone())).eq(found.iter().filter(|d| here(d)).cloned())
            && found.iter().all(|d| d.source.is_some() || d.page.is_some())
    }

    fn resolve_finding(&self, i: usize, mut d: Diagnostic) -> Diagnostic {
        if let Some(s) = &mut d.source
            && let Some(parsed) = self.chapter(s.chapter)
        {
            let at = &self.diagnostics.index.anchors[i];
            let now = parsed.blocks.prefix(at.index);
            let shift = |n: usize, old: usize, new: usize| {
                if new >= old { n + (new - old) } else { n - (old - new) }
            };
            for p in [&mut s.start, &mut s.end] {
                p.utf8 = shift(p.utf8, at.original.utf8, now.utf8);
                p.utf16 = shift(p.utf16, at.original.utf16, now.utf16);
            }
        }
        d
    }

    fn line_finding(&self, (id, fragment, line, kind): Placement<'_>) -> Diagnostic {
        use crate::WordDivision;
        let mut d = match kind {
            LineNotice::Spacing(ratio) => Diagnostic::warning(
                "raggedLine",
                format!("Justification would require {ratio:.1} times the normal word space in '{}'", line.text()),
            ),
            LineNotice::Number => {
                let mut message = format!("The number '{}' is wider than its line", line.text());
                if let Some(target) = self.resource_target(id) {
                    use std::fmt::Write;
                    let _ = write!(message, " in {} of '{}'", target.field, target.id);
                }
                Diagnostic::warning("numberOverflow", message)
            }
            LineNotice::JoiningWord => Diagnostic::warning(
                "unbreakableWordOverflow",
                format!("The joining word '{}' is wider than its line", line.text()),
            ),
            LineNotice::Division(WordDivision::Character) => Diagnostic::warning(
                "wordDividedByCharacter",
                format!("A word was divided between characters to fit '{}'", line.text()),
            ),
            LineNotice::Division(WordDivision::Syllable) => Diagnostic {
                code: "wordDividedBySyllable",
                severity: crate::Severity::Info,
                message: format!("A word was divided at a syllable to fit '{}'", line.text()),
                page: None,
                source: None,
                details: None,
            },
        };
        d.page = Some(id.location.page);
        d.source = self.line_source(fragment, line);
        d
    }

    /// Number of findings without resolving any edited source positions.
    pub fn diagnostic_count(&self) -> usize {
        self.diagnostics.index.original.len() + self.pages.extent()
    }

    /// Copy one finding in publication order with its current source
    /// position. Does not materialize other findings after an edit.
    pub fn diagnostic(&self, index: usize) -> Option<Diagnostic> {
        let f = &self.diagnostics;
        let Some(cell) = f.resolved.as_deref() else { return f.index.original.get(index).cloned() };
        if let Some(all) = cell.get() {
            return all.get(index).cloned();
        }
        if let Some(d) = f.index.original.get(index) {
            return Some(self.resolve_finding(index, d.clone()));
        }
        Some(self.line_finding(self.placed_finding(index)?))
    }

    fn placed_finding(&self, index: usize) -> Option<Placement<'_>> {
        let offset = index.checked_sub(self.diagnostics.index.original.len())?;
        let (_, start, page) = self.pages.locate(|_, total| offset < total)?;
        page.placement_findings().nth(offset - start)
    }

    /// Typed configuration path, original value and effective percentage
    /// for a `sideColumnPercentClamped` finding in this snapshot. No other
    /// findings are resolved. Returns `None` if the index is unrelated.
    pub fn diagnostic_side_column(&self, index: usize) -> Option<&crate::composed::Issue> {
        let findings = &self.diagnostics.index;
        if findings.original.get(index)?.code != "sideColumnPercentClamped" {
            return None;
        }
        self.styles().side_column_issues().get(index.checked_sub(findings.first_side_issue)?)
    }

    /// Extra geometry for a `calloutOverflow` returned by
    /// [Self::diagnostic]. The index belongs to this revision. Returns
    /// `None` for every other diagnostic or an out-of-range index.
    pub fn diagnostic_callout(&self, index: usize) -> Option<CalloutOverflow> {
        let entries = &self.diagnostics.index.callouts;
        let i = entries.binary_search_by_key(&index, |e| e.0).ok()?;
        Some(entries[i].1)
    }

    /// Line that produced this placement finding, if any. The address
    /// belongs to this snapshot. [Self::resource_target] resolves a table
    /// cell, caption or note without interpreting the message text.
    pub fn diagnostic_line(&self, index: usize) -> Option<crate::LineId> {
        Some(self.placed_finding(index)?.0)
    }

    /// Parser and composition findings followed by line findings in page
    /// and reading order. The first lookup resolves and caches all current
    /// positions. For a virtualized list see [Self::diagnostic].
    pub fn diagnostics(&self) -> &[Diagnostic] {
        let f = &self.diagnostics;
        let Some(cell) = f.resolved.as_deref() else { return &f.index.original };
        cell.get_or_init(|| {
            let mut out = Vec::with_capacity(self.diagnostic_count());
            out.extend(f.index.original.iter().cloned().enumerate().map(|(i, d)| self.resolve_finding(i, d)));
            if self.pages.extent() != 0 {
                for page in self.pages() {
                    out.extend(page.placement_findings().map(|line| self.line_finding(line)));
                }
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    #[test]
    fn protected_intervals_cover_exactly_the_touching_blocks() {
        for text in ["", "\r\n\r\nEast.\r\n\r\nOué.\r\n\r\n🪶.\r\n", "A\n\nB\n\nC\n\nD", "# Heading\n\nNew.\n\nEnd."]
        {
            let doc = Document::markdown(text);
            let parsed = Arc::new(doc.parse(0).unwrap());
            for a in 0..=text.len() {
                for b in a..=text.len() {
                    let Ok(range) = doc.range(0, a..b) else { continue };
                    let at = Diagnostic::warning("test", "check").at(range);
                    let findings = Findings::new(vec![at], std::slice::from_ref(&parsed));
                    for i in 0..parsed.len() {
                        let block = parsed.range(i).unwrap();
                        let overlaps = block.start.utf8 <= b && block.end.utf8 >= a;
                        assert_eq!(
                            findings.covers(BlockId { chapter: 0, index: i }),
                            overlaps,
                            "{text:?} {range:?} {block:?}"
                        );
                        assert!(!findings.covers(BlockId { chapter: 1, index: i }));
                        if !overlaps {
                            assert_eq!(findings.index.anchors[0].index > i, block.end.utf8 < a);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn shorter_nested_findings_cannot_hide_a_longer_span() {
        let doc = Document::markdown("A\n\nB\n\nC\n\nD\n\nE");
        let chapter = Arc::new(doc.parse(0).unwrap());
        let mut findings = Vec::new();
        for r in [3..4, 0..10, 6..7] {
            findings.push(Diagnostic::warning("test", "check").at(doc.range(0, r).unwrap()));
        }
        let findings = Findings::new(findings, &[chapter]);
        for i in 0..5 {
            assert_eq!(findings.covers(BlockId { chapter: 0, index: i }), i != 4);
        }
    }
}
