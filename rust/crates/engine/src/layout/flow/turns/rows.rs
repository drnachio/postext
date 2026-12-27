//! The lines of a paragraph that stand beside an object.
use crate::{Measures, Paragraph};
use std::sync::Arc;

/// The measure of each line beside an object, up to the first whole one.
pub(super) struct Rows {
    widths: Vec<f64>,
    indents: Vec<f64>,
}

impl Rows {
    /// `opens` tells whether the first line opens its paragraph.
    pub(super) fn new(insets: &[[f64; 2]], width: f64, style: &crate::ParagraphStyle, opens: bool) -> Self {
        let mut rows = Self { widths: vec![], indents: vec![] };
        if insets.is_empty() {
            return rows;
        }
        for (n, [start, end]) in insets.iter().copied().chain([[0.; 2]]).enumerate() {
            rows.widths.push((width - end).max(0.001));
            rows.indents.push(start + if opens && n == 0 { style.first_indent } else { style.indent });
        }
        rows
    }

    pub(super) fn measures<'a>(&'a self, whole: &'a f64) -> Measures<'a> {
        if self.widths.is_empty() {
            return Measures::uniform(whole);
        }
        Measures { widths: &self.widths, indents: &self.indents, looseness: 0, avoid_hyphens: &[], whole_words: true }
    }

    /// A line that reads from the right starts at the end of its own measure.
    pub(super) fn turn(&self, paragraph: &mut Paragraph, first: usize, whole: f64, style: &crate::ParagraphStyle) {
        if !style.rtl || style.writing.vertical() {
            return;
        }
        for (line, width) in Arc::make_mut(&mut paragraph.lines)[first..].iter_mut().zip(&self.widths) {
            if *width < whole {
                Arc::make_mut(line).offset += whole - width;
            }
        }
    }
}
