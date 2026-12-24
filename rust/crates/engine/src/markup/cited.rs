//! Adapt formatted runs directly to the paragraph input. Keep source
//! projection in Text::decorated so a substitution never shifts the
//! original offsets of the text that follows it.
use super::{Attributes, Inline, Marks, Span, Text, text::Builder};
use crate::citations::csl::{Entry, Rich, Vertical};
use std::sync::Arc;

fn push(out: &mut Builder, text: &str, marks: &Marks, role: Inline, attrs: &Attributes) {
    out.push(text, out.position(), marks, role, attrs, None)
}

/// Whether an address is a run of its own. A text without any formatting
/// is read word by word, and there an address begins after a space: the
/// one of `<https://…>` breaks as the word around it does.
fn addressed(content: &Rich) -> bool {
    let mut open = true;
    content.runs().iter().any(|run| {
        let own = open && crate::paragraph::address(&run.text) || run.format != Default::default();
        open = run.text.ends_with(char::is_whitespace);
        own || run.text.split_whitespace().skip(1).any(crate::paragraph::address)
    })
}

fn rich(out: &mut Builder, content: &Rich, original: &Marks, href: Option<&str>, in_note: bool, formatted: bool) {
    let apart = formatted || *original != Marks::default() || addressed(content);
    for run in content.runs() {
        let f = run.format;
        let marks = Marks {
            bold: original.bold || f.bold,
            italic: original.italic != f.italic,
            underline: original.underline || f.underline,
            strike: original.strike,
            small_caps: original.small_caps,
            character: original.character.clone(),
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
        if apart && (run.href.is_some() || crate::paragraph::address(&run.text)) {
            attrs.insert("run".into(), String::new());
        }
        if in_note {
            attrs.insert("warichu".into(), "true".into());
        }
        push(out, &run.text, &marks, role, &attrs);
    }
}

impl Text {
    pub(crate) fn cited(span: &Span, content: &Rich, href: Option<&str>, missing: &str, warichu: bool) -> Self {
        let mut out = Builder::default();
        rich(&mut out, content, &span.marks, href, warichu, !missing.is_empty());
        if !missing.is_empty() {
            push(&mut out, " ", &span.marks, Inline::Text, &Attributes::new());
            push(&mut out, missing, &Marks { bold: true, ..span.marks.clone() }, Inline::Text, &Attributes::new());
        }
        out.finish()
    }

    pub(crate) fn citation_call(span: &Span, name: &str, id: Arc<str>, label: &str) -> Self {
        let mut out = Builder::default();
        push(&mut out, name, &span.marks, Inline::Text, &span.attrs);
        push(&mut out, label, &span.marks.upright(), Inline::Footnote(id), &span.attrs);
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
        rich(&mut out, &entry.body, &marks, None, false, !entry.label.is_empty());
        out.finish()
    }
}
