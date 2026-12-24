use super::super::book::{Destination, authored_link};
use super::{Reader, Xml};
use crate::{
    Inline, Result,
    markup::{Span, Text},
};
use std::fmt::Write;

pub(super) fn math(out: &mut String, tex: &str, value: &str) -> Result<()> {
    write!(out, "<span role=\"math\" aria-label=\"{}\">{}</span>", Xml(tex), Xml(value))?;
    Ok(())
}

/// `references` are the marks the labels of references add to their own.
pub(super) fn marked(out: &mut String, s: &Span, text: &str, hard: bool, references: (bool, bool)) -> Result<()> {
    let (bold, italic) = if matches!(s.role, Inline::Reference(_)) { references } else { (false, false) };
    let mut tags = vec![];
    if s.marks.bold || bold {
        tags.push("strong")
    }
    if s.marks.italic || italic {
        tags.push("em")
    }
    if s.marks.underline {
        tags.push("u")
    }
    if s.marks.strike {
        tags.push("s")
    }
    match &s.role {
        Inline::Code => tags.push("code"),
        Inline::Mark(name) if name.as_ref() == "sup" => tags.push("sup"),
        Inline::Mark(name) if name.as_ref() == "sub" => tags.push("sub"),
        Inline::Mark(name) if name.as_ref() == "mark" => tags.push("mark"),
        Inline::Mark(name) if matches!(name.as_ref(), "rtl" | "ltr") => write!(out, "<bdi dir=\"{name}\">")?,
        _ => (),
    }
    for t in &tags {
        write!(out, "<{t}>")?
    }
    match &s.role {
        Inline::Ruby(r, _) => write!(out, "<ruby>{}<rp>(</rp><rt>{}</rt><rp>)</rp></ruby>", Xml(text), Xml(r))?,
        Inline::Math(tex) => math(out, tex, if text == "\u{fffc}" { tex } else { text })?,
        Inline::Object(k, _) if k.as_ref() == "gap" => write!(out, "{}", Xml(text))?,
        Inline::Object(_, alt) if !alt.is_empty() => write!(out, "{}", Xml(alt))?,
        _ if hard && text.contains(['\n', '\u{2028}']) => {
            for (i, piece) in text.split(['\n', '\u{2028}']).enumerate() {
                if i > 0 {
                    out.push_str("<br/>")
                }
                write!(out, "{}", Xml(piece))?
            }
        }
        _ => write!(out, "{}", Xml(text))?,
    }
    for t in tags.iter().rev() {
        write!(out, "</{t}>")?
    }
    if matches!(&s.role,Inline::Mark(name) if matches!(name.as_ref(),"rtl"|"ltr")) {
        out.push_str("</bdi>")
    }
    Ok(())
}
/// What a link of the text is for. Each has a class of its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Link {
    Note,
    /// Words that lead to another place of the book.
    Reference,
    /// A citation, to its entry of the bibliography.
    Citation,
    /// A term, to its entry of the glossary.
    Term,
    Web,
}
impl Link {
    pub fn of(span: &Span) -> Option<Self> {
        match &span.role {
            Inline::Footnote(_) => return Some(Self::Note),
            Inline::Reference(_) => return Some(Self::Reference),
            _ => (),
        }
        let url = authored_link(span)?;
        Some(match () {
            _ if url.starts_with("#ref-") => Self::Citation,
            _ if url.starts_with("#gls-") => Self::Term,
            _ if url.starts_with('#') => Self::Reference,
            _ => Self::Web,
        })
    }
    pub fn class(self) -> &'static str {
        match self {
            Self::Note => "pt-noteref",
            Self::Reference => "pt-ref",
            Self::Citation => "pt-cite",
            Self::Term => "pt-gls-ref",
            Self::Web => "",
        }
    }
    /// Whether the settings of the links of the text reach it.
    fn styled(self, span: &Span) -> bool {
        matches!(self, Self::Reference | Self::Web) && !matches!(span.role, Inline::Reference(_))
    }
}
impl Reader<'_> {
    pub(super) fn resolve(&self, destination: Destination<'_>) -> Option<String> {
        match destination {
            Destination::Item(i) => self.included(i).then(|| self.link(i)),
            Destination::Url(url) => Some(url.to_owned()),
        }
    }
    pub(super) fn open_link(&self, out: &mut String, i: usize, k: usize, span: &Span, identify: bool) -> Result<bool> {
        let id = self.book.items[i].read.id;
        let mut note = false;
        let target = match &span.role {
            Inline::Reference(key) => self.book.target(key).filter(|&p| self.included(p)).map(|p| self.link(p)),
            Inline::Footnote(key) => {
                note = true;
                self.book.note(id.chapter, key).filter(|&p| self.included(p)).map(|p| self.link(p))
            }
            _ => authored_link(span).and_then(|url| self.book.destination(url)).and_then(|d| self.resolve(d)),
        };
        let Some(url) = target else { return Ok(false) };
        write!(out, "<a href=\"{}\"", Xml(&url))?;
        if let Some(kind) = Link::of(span) {
            let class = if self.assets.has_links && kind.styled(span) { "link" } else { kind.class() };
            if !class.is_empty() {
                write!(out, " class=\"{class}\"")?;
            }
        }
        if note {
            write!(out, " role=\"doc-noteref\"{}", self.kind("noteref"))?;
            if identify {
                write!(out, " id=\"ref-{i}-{k}\"")?
            }
        }
        out.push('>');
        Ok(true)
    }
    pub(super) fn page_mark(&self, out: &mut String, page: usize) -> Result<()> {
        let label = self.book.view.page(page).map_or("", |p| &*p.label);
        write!(
            out,
            "<span id=\"page-{}\" role=\"doc-pagebreak\"{} aria-label=\"{}\"></span>",
            page + 1,
            self.kind("pagebreak"),
            Xml(label)
        )?;
        Ok(())
    }
    pub(super) fn inline(
        &self,
        out: &mut String,
        i: usize,
        t: &Text,
        breaks: &[(usize, usize)],
        hard: bool,
    ) -> Result<()> {
        let mut marks = breaks.iter().peekable();
        let read = self.book.items[i].read;
        let mut fields = if self.assets.has_fields && hard && t.value.contains('\t') {
            super::fields::Fields::new(&self.book, i, t)
        } else {
            super::fields::Fields::default()
        };
        fields.open(out)?;
        let caption = !self.fixed && read.first.caption.as_deref().is_some_and(|c| std::ptr::eq(c, t));
        let mut written = 0;
        let mut continued = false;
        if let Some(cap) = read.initial()
            && read.text.is_some_and(|value| std::ptr::eq(value, t))
        {
            while let Some(&&(0, page)) = marks.peek() {
                self.page_mark(out, page)?;
                marks.next();
            }
            continued = self.opening(out, i, t, cap)?;
            written = cap.exchange_plain.end;
        }
        for (k, (span, text)) in t.runs().enumerate() {
            if written != 0 && span.range.end <= written {
                continue;
            }
            while let Some(&&(at, page)) = marks.peek()
                && at <= span.range.start
            {
                self.page_mark(out, page)?;
                marks.next();
            }
            #[cfg(feature = "course")]
            if self.unit.is_some() && self.exercise_span(out, i, k, t, text)? {
                continue;
            }
            let mut unit = span.range.start.max(written);
            let mut start =
                if unit == span.range.start { 0 } else { super::opening::byte(text, unit - span.range.start)? };
            // Split a styled run only at a real field or hard break. Keep
            // page markers inside the link when they fall within its text.
            loop {
                let limit = fields.next().unwrap_or(span.range.end).min(span.range.end);
                if limit < unit {
                    return Err(crate::Error::InvalidPosition);
                }
                if limit > unit || span.range.is_empty() {
                    let link = (continued && k == 0) || self.open_link(out, i, k, span, true)?;
                    continued = false;
                    let note = link && matches!(span.role, Inline::Footnote(_));
                    if note {
                        out.push_str("<sup>")
                    }
                    while let Some(&&(at, page)) = marks.peek()
                        && at < limit
                    {
                        let len = super::opening::byte(&text[start..], at.saturating_sub(unit))?;
                        if len > 0 {
                            marked(out, span, &text[start..start + len], hard, self.book.references())?
                        }
                        self.page_mark(out, page)?;
                        marks.next();
                        start += len;
                        unit = unit.max(at);
                    }
                    let end = if limit == span.range.end {
                        text.len()
                    } else {
                        start + super::opening::byte(&text[start..], limit - unit)?
                    };
                    if !self.inline_object(out, i, span)? {
                        let words = &text[start..end];
                        if k == 0 && caption && span.replacement == Some(0..0) {
                            out.push_str("<span class=\"pt-label\">");
                            let words = super::figures::label_words(words);
                            marked(out, span, words, hard, self.book.references())?;
                            out.push_str("</span>");
                        } else {
                            marked(out, span, words, hard, self.book.references())?;
                        }
                    }
                    if note {
                        out.push_str("</sup>")
                    }
                    if link {
                        out.push_str("</a>")
                    }
                    start = end;
                }
                if limit == span.range.end {
                    break;
                }
                while let Some(&&(at, page)) = marks.peek()
                    && at <= limit
                {
                    self.page_mark(out, page)?;
                    marks.next();
                }
                fields.advance(out)?;
                unit = limit + 1;
                start += super::opening::byte(&text[start..], 1)?;
            }
        }
        fields.close(out);
        for &(_, page) in marks {
            self.page_mark(out, page)?
        }
        Ok(())
    }
    pub(super) fn backlinks(&self, out: &mut String, i: usize) -> Result<()> {
        for b in &self.book.items[i].backlinks {
            let part = if self.fixed { self.book.call_page(b.item, b.span) } else { self.part(b.item) };
            if !self.included(b.item) {
                continue;
            }
            #[cfg(feature = "course")]
            if self.fixed && self.unit.as_ref().is_some_and(|u| !u.pages.contains(&part)) {
                continue;
            }
            let target = self.href(part, &format!("ref-{}-{}", b.item, b.span));
            write!(out, " <a href=\"{target}\" role=\"doc-backlink\" aria-label=\"Back to text\">↩︎</a>")?
        }
        Ok(())
    }
}
