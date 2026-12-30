//! The designer can opt into inline emphasis. Compose those marks
//! with the title's own runs, preserving original UTF-16 boundaries
//! through markup removal, row breaking and ellipsis.
use super::{GENERATED, Label};
use crate::markup::{Inline, Marks, Span, Text};

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub(super) struct Face {
    bold: bool,
    italic: bool,
    script: Option<&'static str>,
    chip: Option<std::sync::Arc<Span>>,
}

impl Face {
    fn from_span(s: &Span) -> Self {
        let script = match &s.role {
            Inline::Mark(name) if name.as_ref() == "sup" => Some("sup"),
            Inline::Mark(name) if name.as_ref() == "sub" => Some("sub"),
            Inline::Mark(name) if name.as_ref() == "tcy" => Some("tcy"),
            Inline::Mark(name) if name.as_ref() == "upright" => Some("upright"),
            Inline::Mark(name) if name.as_ref() == "sideways" => Some("sideways"),
            _ => None,
        };
        let chip = matches!(&s.role, Inline::Object(name, _) if name.as_ref() == "chip")
            .then(|| std::sync::Arc::new(s.clone()));
        Self { bold: s.marks.bold, italic: s.marks.italic, script, chip }
    }
}

impl Label {
    pub(super) fn emphasis(&mut self, text: &Text, start: usize) {
        for s in &*text.spans {
            let face = Face::from_span(s);
            if face == Face::default() {
                continue;
            }
            self.faces.resize(self.offsets.len(), Face::default());
            for value in &mut self.faces[start + s.range.start..start + s.range.end] {
                value.bold |= face.bold;
                value.italic |= face.italic;
                value.script = face.script.or(value.script);
                if face.chip.is_some() {
                    value.chip.clone_from(&face.chip);
                }
            }
        }
    }

    pub(in crate::layout) fn rich(&mut self) {
        if !self.text.contains(['*', '_', '~', '^', '\\', ':']) {
            return;
        }
        let text = crate::markup::design_text(&self.text);
        if text.value.as_ref() == self.text {
            return;
        }
        let mut offsets = Vec::with_capacity(text.units());
        let mut faces = Vec::new();
        for n in 0..text.units() {
            let at = text.original(n).unwrap_or(usize::MAX);
            offsets.push(self.offsets.get(at).copied().unwrap_or(GENERATED));
            if !self.faces.is_empty() {
                faces.push(self.faces.get(at).cloned().unwrap_or_default());
            }
        }
        self.faces = faces;
        self.offsets = offsets;
        self.emphasis(&text, 0);
        self.text = text.value.to_string();
    }

    /// The paragraph shaper works in row-local display coordinates.
    /// Attach the manuscript mapping only to the final, fitted rows.
    pub(super) fn styled(&self, raw: &str, at: usize) -> Text {
        let mut text = Text::plain(raw, 0);
        if at >= self.faces.len() || raw.is_empty() {
            return text;
        }
        let mut spans = Vec::new();
        let mut start = 0;
        while start < text.units() {
            let face = self.faces.get(at + start).cloned().unwrap_or_default();
            let mut end = start + 1;
            while end < text.units() && self.faces.get(at + end).cloned().unwrap_or_default() == face {
                end += 1;
            }
            let mut span = face.chip.as_deref().unwrap_or(&text.spans[0]).clone();
            span.range = start..end;
            span.marks = Marks { bold: face.bold, italic: face.italic, ..Default::default() };
            if let Some(script) = face.script.filter(|_| face.chip.is_none()) {
                span.role = Inline::Mark(script.into());
            }
            spans.push(span);
            start = end;
        }
        text.spans = spans.into();
        text
    }
}
