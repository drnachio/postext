//! Text put together for a generated row from several places of a book.
use super::text::Builder;
use super::{Attributes, Inline, Marks, Text};

#[derive(Default)]
pub(crate) struct Runs(Vec<(String, Marks, Inline)>, bool);

impl Runs {
    /// Keep what follows apart, so that no letters are kerned across.
    pub fn part(&mut self) {
        self.1 = true;
    }

    /// A run of its own.
    pub fn own(&mut self, text: &str, marks: &Marks) {
        self.part();
        self.push(text, marks);
        self.part();
    }

    pub fn push(&mut self, text: &str, marks: &Marks) {
        self.with(text, marks, Inline::Text);
    }

    /// Text that leads to an anchor of the document, where there is one.
    pub fn linked(&mut self, text: &str, marks: &Marks, target: Option<&str>) {
        self.with(text, marks, target.map_or(Inline::Text, |key| Inline::Link(format!("#{key}").into())));
    }

    fn with(&mut self, text: &str, marks: &Marks, role: Inline) {
        if text.is_empty() {
            return;
        }
        let apart = std::mem::take(&mut self.1);
        match self.0.last_mut() {
            Some((prior, m, r)) if !apart && m == marks && *r == role => prior.push_str(text),
            _ => self.0.push((text.into(), marks.clone(), role)),
        }
    }

    /// The text of the last run.
    pub fn last(&self) -> Option<&str> {
        self.0.last().map(|(text, ..)| text.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Without the spaces at its ends, and with single ones inside each run.
    pub fn folded(mut self) -> Text {
        for (text, ..) in &mut self.0 {
            let mut out = String::with_capacity(text.len());
            let mut spaces = String::new();
            for c in text.chars() {
                if c.is_whitespace() {
                    spaces.push(c);
                    continue;
                }
                out.push_str(if spaces.chars().nth(1).is_some() { " " } else { &spaces });
                spaces.clear();
                out.push(c);
            }
            out.push_str(if spaces.chars().nth(1).is_some() { " " } else { &spaces });
            *text = out;
        }
        if let Some((text, ..)) = self.0.first_mut() {
            *text = text.trim_start().into();
        }
        if let Some((text, ..)) = self.0.last_mut() {
            text.truncate(text.trim_end().len());
        }
        self.finish()
    }

    pub fn finish(self) -> Text {
        let mut b = Builder::new(self.0.iter().map(|(text, ..)| text.len()).sum());
        for (text, marks, role) in self.0 {
            b.part();
            b.push(&text, b.position(), &marks, role, &Attributes::new(), None);
        }
        b.finish()
    }

    /// The runs of a text already parsed.
    pub fn extend(&mut self, text: &Text) {
        for (span, part) in text.runs() {
            self.part();
            self.with(part, &span.marks, span.role.clone());
        }
    }
}

impl From<&str> for Runs {
    fn from(text: &str) -> Self {
        let mut runs = Self::default();
        runs.push(text, &Marks::default());
        runs
    }
}
