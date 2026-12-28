//! Adapt formatted runs directly to the paragraph input. Keep source
//! projection in Text::decorated so a substitution never shifts the
//! original offsets of the text that follows it.
use super::{Attributes, Inline, Marks, Span, Text, text::Builder};
use crate::{
    citations::csl::{Entry, Rich, Vertical},
    style::annotations,
};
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

/// How the runs of a citation join the text around them.
#[derive(Default)]
struct Setting<'a> {
    href: Option<&'a str>,
    /// The folded note that holds them.
    note: Option<usize>,
    /// Drop the last full stop: the mark after the citation provides it.
    closed: bool,
    /// Formatted text stands beside them.
    formatted: bool,
    /// The text around them reads from right to left.
    rtl: bool,
    /// What tells their passage from another.
    at: usize,
}

/// The direction of the first letter, if there is one.
fn reads(content: &Rich) -> Option<bool> {
    content.runs().iter().flat_map(|run| run.text.chars()).find_map(|c| {
        let rtl = matches!(postext_bidi::class_code(c.into()), postext_bidi::R | postext_bidi::AL);
        (rtl || c.is_alphabetic()).then_some(rtl)
    })
}

/// Adapt the runs of a citation.
fn rich(out: &mut Builder, content: &Rich, (original, outer): (&Marks, &Attributes), set: Setting<'_>) {
    let mut passages = Attributes::new();
    match set.note {
        Some(id) => annotations::enclose("warichu", id, outer, &mut passages),
        None => passages = annotations::inherited(outer),
    }
    // A work in the other direction keeps its punctuation around it.
    let around = passages.get(annotations::ISOLATE).map_or(set.rtl, |name| name.starts_with("rtl"));
    if let Some(rtl) = reads(content).filter(|rtl| *rtl != around) {
        passages.insert(annotations::ISOLATE.into(), format!("{}/{}", if rtl { "rtl" } else { "ltr" }, set.at));
    }
    let apart = set.formatted || *original != Marks::default() || addressed(content);
    let runs = content.runs();
    for (i, run) in runs.iter().enumerate() {
        let f = run.format;
        let marks = Marks {
            bold: original.bold || f.bold,
            italic: original.italic != f.italic,
            underline: original.underline || f.underline,
            strike: original.strike,
            small_caps: original.small_caps,
            character: original.character.clone(),
        };
        // An address leads to its own page and not to the entry.
        let target = run.href.as_deref().or(set.href);
        let mark = match f.vertical {
            Vertical::Superscript => Some("sup"),
            Vertical::Subscript => Some("sub"),
            _ if f.small_caps => Some("smallcaps"),
            _ => None,
        };
        let mut attrs = passages.clone();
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
        let text = if set.closed && i + 1 == runs.len() { run.text.strip_suffix('.') } else { None };
        push(out, text.unwrap_or(&run.text), &marks, role, &attrs);
    }
}

impl Text {
    /// Whether each span opens with a CJK pause, stop or closing bracket.
    pub(crate) fn closings(&self) -> Vec<bool> {
        const MARKS: [char; 13] = ['，', '。', '、', '；', '：', '！', '？', '）', '」', '』', '】', '》', '〕'];
        self.runs().map(|(s, text)| !matches!(s.role, Inline::Citation(_)) && text.starts_with(MARKS)).collect()
    }

    /// A citation in place of its key. In a folded `note` the name that the
    /// sentence needs stays outside, and a closing mark after it is known.
    /// The text of a `noted` one follows the raised number of its note.
    pub(crate) fn cited(
        span: &Span,
        content: &Rich,
        href: Option<&str>,
        missing: &str,
        note: Option<(&str, bool)>,
        (noted, rtl): (bool, bool),
    ) -> Self {
        let mut out = Builder::default();
        let at = span.replacement.as_ref().map_or(span.range.start, |r| r.start);
        if let Some((name, _)) = note.filter(|n| !n.0.is_empty()) {
            push(&mut out, name, &span.marks, Inline::Text, &span.attrs);
        }
        let set = Setting {
            href,
            note: note.map(|_| at),
            closed: note.is_some_and(|n| n.1),
            formatted: noted || !missing.is_empty(),
            rtl,
            at,
        };
        rich(&mut out, content, (&span.marks, &span.attrs), set);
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

    /// The text of a note that a citation makes, all of it in the place of
    /// the citation.
    #[cfg(feature = "publication")]
    pub(crate) fn generated(&self) -> Self {
        let mut text = self.clone();
        for span in Arc::make_mut(&mut text.spans) {
            span.replacement = Some(0..0);
        }
        text
    }

    pub(crate) fn bibliography(entry: &Entry, right: bool, rtl: bool) -> Self {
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
        let set = Setting { formatted: !entry.label.is_empty(), rtl, ..Setting::default() };
        rich(&mut out, &entry.body, (&marks, &attrs), set);
        out.finish()
    }
}
