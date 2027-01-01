//! Group edited Word copies of the exact same typed source span, within
//! one chapter. Keep proposals in projection order. Equal text in two
//! different fields, or two lines of a wrapped field, remains independent.
use super::{ChangeKind, Edit, Issue};
use indexmap::IndexMap;
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Copies(BTreeMap<(usize, usize), IndexMap<String, Vec<Edit>>>);

impl Copies {
    pub fn record(&mut self, at: &Range<usize>, value: String, edits: Vec<Edit>) {
        self.0.entry((at.start, at.end)).or_default().entry(value).or_insert(edits);
    }

    pub fn finish(self, edits: &mut Vec<Edit>, reason: &'static str) {
        for ((start, end), alternatives) in self.0 {
            let competing = alternatives.len() > 1;
            for (text, proposal) in alternatives {
                if competing {
                    edits.push(Edit {
                        at: start..end,
                        text,
                        kind: ChangeKind::Text,
                        citation: None,
                        issue: Some(Issue::Copies(reason)),
                    });
                } else {
                    edits.extend(proposal);
                }
            }
        }
    }
}
