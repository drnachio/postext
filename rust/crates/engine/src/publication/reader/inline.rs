use super::super::book::Destination;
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

/// The words of a passage: as they are, or already written with their places.
#[derive(Clone, Copy)]
pub(super) enum Words<'a> {
    Plain(&'a str),
    Set(&'a str),
}
/// `references` are the marks the labels of references add to their own.
/// A `nested` run stands in the elements of its passages.
pub(super) fn marked(
    out: &mut String,
    s: &Span,
    text: &str,
    hard: bool,
    references: (bool, bool),
    nested: bool,
) -> Result<()> {
    passage(out, s, Words::Plain(text), hard, references, nested)
}
pub(super) fn passage(
    out: &mut String,
    s: &Span,
    text: Words<'_>,
    hard: bool,
    references: (bool, bool),
    nested: bool,
) -> Result<()> {
    let (text, set) = match text {
        Words::Plain(text) => (text, None),
        Words::Set(set) => ("", Some(set)),
    };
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
        Inline::Mark(name) if !nested && name.as_ref() == "mark" => tags.push("mark"),
        Inline::Mark(name) if !nested && matches!(name.as_ref(), "rtl" | "ltr") => write!(out, "<bdi dir=\"{name}\">")?,
        _ => (),
    }
    // The bases of one word share an element, unless they are a link.
    let ruby = if let Inline::Ruby(reading, _) = &s.role { Some(reading) } else { None };
    let whole = ruby.is_some() && (!nested || s.hyperlink().is_some());
    if whole {
        out.push_str("<ruby>");
    }
    for t in &tags {
        write!(out, "<{t}>")?
    }
    match &s.role {
        _ if let Some(set) = set => out.push_str(set),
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
    if let Some(reading) = ruby {
        write!(out, "<rt>{}</rt>", Xml(reading))?;
    }
    if whole {
        out.push_str("</ruby>");
    }
    if !nested && matches!(&s.role,Inline::Mark(name) if matches!(name.as_ref(),"rtl"|"ltr")) {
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
    /// The number of a page in a generated list.
    Page,
    Web,
}
impl Link {
    pub fn of(span: &Span) -> Option<Self> {
        match &span.role {
            Inline::Footnote(_) => return Some(Self::Note),
            Inline::Reference(_) => return Some(Self::Reference),
            _ => (),
        }
        let url = span.hyperlink()?;
        Some(match () {
            _ if url.starts_with("#ref-") => Self::Citation,
            _ if url.starts_with("#gls-") => Self::Term,
            _ if url.starts_with("#index-mark-") => Self::Page,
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
            Self::Page => "pt-pageref",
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
            _ => span.hyperlink().and_then(|url| self.book.destination(url)).and_then(|d| self.resolve(d)),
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
        self.runs(out, i, t, 0, breaks, hard)
    }
    /// Some of the text of an item, with the marks of the pages that start
    /// before the text at `next`.
    pub(super) fn part_of(
        &self,
        out: &mut String,
        i: usize,
        t: &Text,
        range: std::ops::Range<usize>,
        breaks: &mut &[(usize, usize)],
        next: usize,
    ) -> Result<()> {
        let (here, rest) = breaks.split_at(breaks.partition_point(|b| b.0 < next));
        *breaks = rest;
        let here: Vec<_> = here.iter().map(|&(at, page)| (at.saturating_sub(range.start), page)).collect();
        let first = t.spans.partition_point(|s| s.range.end <= range.start);
        self.runs(out, i, &t.part(range), first, &here, true)
    }
    /// `first` is the number of the first run in the text of the item.
    fn runs(
        &self,
        out: &mut String,
        i: usize,
        t: &Text,
        first: usize,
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
        let own = read.text.is_some_and(|value| std::ptr::eq(value, t));
        let style = super::nest::style_of(&self.book, i, own);
        let rules = super::nest::Rules { style };
        let authored = (own && read.first.generated.is_none()).then_some(read.block);
        let cut = if self.fixed { None } else { super::nest::cut(t, authored, style) };
        let (t, ids) = cut.as_ref().map_or((t, None), |(t, ids)| (t, Some(ids)));
        let (mut nest, mut levels) = (super::nest::Nest::default(), vec![]);
        let mut words = super::nest::Words::default();
        for (j, (span, text)) in t.runs().enumerate() {
            let k = first + ids.map_or(j, |ids| ids[j]);
            if written != 0 && span.range.end <= written {
                continue;
            }
            while let Some(&&(at, page)) = marks.peek()
                && at <= span.range.start
            {
                self.page_mark(out, page)?;
                marks.next();
            }
            if self.answers() && self.exercise_span(out, i, k, t, (span, text))? {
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
                    if !self.fixed {
                        rules.levels(span, words.of(t, span), &mut levels)?;
                        nest.enter(out, &levels)?;
                    }
                    let link = (continued && j == 0) || self.open_link(out, i, k, span, true)?;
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
                            marked(out, span, &text[start..start + len], hard, self.book.references(), !self.fixed)?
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
                        if j == 0 && caption && span.replacement == Some(0..0) {
                            out.push_str("<span class=\"pt-label\">");
                            let words = super::figures::label_words(words);
                            marked(out, span, words, hard, self.book.references(), !self.fixed)?;
                            out.push_str("</span>");
                        } else {
                            let mut from = 0;
                            for (a, b) in if self.fixed { vec![] } else { super::nest::link_cells(style, span, words) }
                            {
                                if a > from {
                                    marked(out, span, &words[from..a], hard, self.book.references(), true)?;
                                }
                                out.push_str("<span class=\"pt-tcy\">");
                                marked(out, span, &words[a..b], hard, self.book.references(), true)?;
                                out.push_str("</span>");
                                from = b;
                            }
                            if from == 0 || from < words.len() {
                                marked(out, span, &words[from..], hard, self.book.references(), !self.fixed)?;
                            }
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
                nest.leave(out, 0)?;
                fields.advance(out)?;
                unit = limit + 1;
                start += super::opening::byte(&text[start..], 1)?;
            }
        }
        nest.leave(out, 0)?;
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
