//! Adapt formatted runs directly to the paragraph input. Keep source
//! projection in Text::decorated so a substitution never shifts the
//! original offsets of the text that follows it.
use super::{Attributes, Inline, Marks, Span, Text, text::Builder};
use crate::citations::csl::{Entry, Rich, Vertical};
use std::sync::Arc;

fn push(out: &mut Builder, text: &str, marks: &Marks, role: Inline, attrs: &Attributes) {
    out.push(text, out.position(), marks, role, attrs, None)
}
fn rich(out: &mut Builder, content: &Rich, original: &Marks, href: Option<&str>, in_note: bool) {
    for run in content.runs() {
        let f = run.format;
        let marks = Marks {
            bold: original.bold || f.bold,
            italic: original.italic != f.italic,
            underline: original.underline || f.underline,
            strike: original.strike,
        };
        let target = href.or(run.href.as_deref());
        let mark = match f.vertical {
            Vertical::Superscript => Some("sup"),
            Vertical::Subscript => Some("sub"),
            _ if f.small_caps => Some("smallcaps"),
            _ => None,
        };
        let mut attrs = Attributes::new();
        let role = if let Some(tag) = mark {
            if let Some(target) = target {
                attrs.insert("href".into(), target.to_owned());
            }
            Inline::Mark(tag.into())
        } else if let Some(target) = target {
            Inline::Link(target.into())
        } else {
            Inline::Text
        };
        if in_note {
            attrs.insert("warichu".into(), "true".into());
        }
        push(out, &run.text, &marks, role, &attrs);
    }
}

impl Text {
    pub(crate) fn cited_caption(&self, prefix: &str, label: Marks, italic: bool) -> Self {
        let mut out = Builder::default();
        push(&mut out, prefix, &label, Inline::Text, &Attributes::new());
        for (s, text) in self.runs() {
            let mut marks = s.marks.clone();
            marks.italic ^= italic;
            push(&mut out, text, &marks, s.role.clone(), &s.attrs);
        }
        out.finish()
    }
    pub(crate) fn cited(span: &Span, content: &Rich, href: Option<&str>, missing: &str, warichu: bool) -> Self {
        let mut out = Builder::default();
        rich(&mut out, content, &span.marks, href, warichu);
        if !missing.is_empty() {
            push(&mut out, " ", &span.marks, Inline::Text, &Attributes::new());
            push(&mut out, missing, &Marks { bold: true, ..span.marks.clone() }, Inline::Text, &Attributes::new());
        }
        out.finish()
    }

    pub(crate) fn citation_call(span: &Span, name: &str, id: Arc<str>, label: &str) -> Self {
        let mut out = Builder::default();
        push(&mut out, name, &span.marks, Inline::Text, &span.attrs);
        push(&mut out, label, &span.marks, Inline::Footnote(id), &span.attrs);
        out.finish()
    }

    pub(crate) fn bibliography(entry: &Entry, right: bool) -> Self {
        let mut out = Builder::default();
        let marks = Marks::default();
        let attrs = Attributes::new();
        if !entry.label.is_empty() {
            if right {
                push(&mut out, " ", &marks, Inline::Mark("label-lead".into()), &attrs);
            }
            push(&mut out, &entry.label.plain(), &marks, Inline::Text, &attrs);
            push(&mut out, "\u{2002}", &marks, Inline::Mark("label-gap".into()), &attrs);
        }
        rich(&mut out, &entry.body, &marks, None, false);
        out.finish()
    }
}
