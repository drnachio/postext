//! A Word reader can reflow words in a fixed-height box even when
//! the review map and every character survive a save.
use super::PageWriter;
use crate::{Diagnostic, Fragment, PlacedLine, markup::Text};

impl PageWriter<'_, '_> {
    pub(super) fn has_advances(&self, placed: &PlacedLine) -> bool {
        placed.line.runs.iter().filter(|r| !r.space && !r.text.is_empty() && r.chip.is_none()).all(|r| {
            self.view.fonts().get(r.font).is_some_and(|face| {
                self.writer.fonts.select(&face.descriptor().family, r.weight, r.italic).source.is_some()
            })
        })
    }

    pub(super) fn check_body_fit(&mut self, f: &Fragment, lines: &[PlacedLine], text: &Text) {
        let first = &lines[0];
        let line = &first.line;
        let prefix = line.inserted_hyphen
            && line.plain.start == 0
            && text.spans.first().is_some_and(|s| s.replacement.as_ref().is_some_and(|r| r.is_empty() && r.start == 0))
            && text
                .spans
                .iter()
                .take_while(|s| s.range.start < line.plain.end)
                .any(|s| s.replacement.as_ref().is_none_or(|r| !r.is_empty()));
        let mut warning = if prefix && !self.has_advances(first) {
            Diagnostic::warning(
                "unfitted-line-prefix",
                "A generated prefix shares a line with a hyphenated word. Font substitution can hide the next line. Embed the measured faces where permitted and check the printed page.",
            )
        } else if !self.writer.warned_body_lines
            && !line.writing.vertical()
            && lines
                .iter()
                .any(|l| l.line.runs.iter().any(|r| r.space) && l.text().trim().contains(' ') && !self.has_advances(l))
        {
            // Report the first affected source once per publication.
            self.writer.warned_body_lines = true;
            Diagnostic::warning(
                "unfitted-body-lines",
                "A fixed-height text box has several lines and lacks font advances for some words. Font substitution can hide lines. Embed the measured faces where permitted and check the printed pages.",
            )
        } else {
            return;
        };
        warning.page = Some(self.page.index);
        warning.source = self.view.source(f.block);
        self.writer.warnings.push(warning);
    }
}
