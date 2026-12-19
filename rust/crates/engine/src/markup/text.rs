use super::model::Jump;
use super::{Attributes, Inline, Marks, Span, Text};
use crate::Offset;
use std::ops::Range;

/// Emit in logical order. Store jumps instead of a source index per character.
#[derive(Default)]
pub(super) struct Builder {
    value: String,
    first: usize,
    units: usize,
    next: usize,
    jumps: Vec<Jump>,
    spans: Vec<Span>,
}

impl Builder {
    pub fn new(size: usize) -> Self {
        Self { value: String::with_capacity(size), ..Self::default() }
    }

    pub fn push(
        &mut self,
        text: &str,
        at: usize,
        marks: &Marks,
        role: Inline,
        attrs: &Attributes,
        replacement: Option<Range<usize>>,
    ) {
        if text.is_empty() {
            return;
        }
        let units = Offset::len_of(text).utf16;
        if self.units == 0 {
            self.first = at;
        } else if at != self.next {
            self.jumps.push(Jump { display: self.units as u32, original: at as u32 });
        }
        self.value.push_str(text);
        if replacement.is_none()
            && let Some(s) = self.spans.last_mut()
            && s.replacement.is_none()
            && s.marks == *marks
            && s.role == role
            && s.attrs == *attrs
            && !matches!(role, Inline::Ruby(..))
        {
            s.range.end += units;
        } else {
            self.spans.push(Span {
                range: self.units..self.units + units,
                marks: marks.clone(),
                role,
                attrs: attrs.clone(),
                replacement,
            });
        }
        self.next = at + units;
        self.units += units;
    }

    pub fn plain(&mut self, text: &str, at: usize) {
        self.push(text, at, &Marks::default(), Inline::Text, &Attributes::new(), None);
    }

    pub fn ends_with(&self, c: char) -> bool {
        self.value.ends_with(c)
    }
    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
    }

    pub fn finish(self) -> Text {
        Text {
            value: self.value.into(),
            units: self.units,
            first: self.first,
            jumps: self.jumps.into(),
            expansions: Default::default(),
            spans: self.spans.into(),
        }
    }
}

impl Text {
    pub(super) fn set_map(&mut self, positions: impl Iterator<Item = usize>) {
        let mut jumps = Vec::new();
        let mut next = 0;
        for (display, original) in positions.enumerate() {
            if display == 0 {
                self.first = original;
            } else if original != next {
                jumps.push(Jump { display: display as u32, original: original as u32 });
            }
            next = original + 1;
        }
        self.jumps = jumps.into();
    }
}
