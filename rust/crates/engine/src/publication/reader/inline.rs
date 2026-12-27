use super::super::book::Destination;
use super::{
    Reader, Xml,
    formulas::Place,
    nav::Name,
    nest::{self, address},
};
use crate::{
    Inline, Result,
    markup::{Span, Text},
};
use std::fmt::Write;

/// The words of a passage: as they are, or already written with their places.
#[derive(Clone, Copy)]
pub(super) enum Words<'a> {
    Plain(&'a str),
    Set(&'a str),
}
/// A `nested` run stands in the elements of its passages.
pub(super) fn marked(
    out: &mut String,
    s: &Span,
    text: &str,
    hard: bool,
    place: Place<'_, '_>,
    nested: bool,
) -> Result<()> {
    passage(out, s, Words::Plain(text), hard, place, nested)
}
pub(super) fn passage(
    out: &mut String,
    s: &Span,
    text: Words<'_>,
    hard: bool,
    place: Place<'_, '_>,
    nested: bool,
) -> Result<()> {
    let (text, set) = match text {
        Words::Plain(text) => (text, None),
        Words::Set(set) => ("", Some(set)),
    };
    if let Inline::Math(tex) = &s.role
        && text == "\u{fffc}"
    {
        return place.formula(out, tex);
    }
    // The labels of references have marks of their own.
    let (bold, italic) =
        if matches!(s.role, Inline::Reference(_)) { place.reader.book.references() } else { (false, false) };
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
    let tongue = s.passage_language().filter(|_| !nested).map(Xml);
    if let Some(tag) = &tongue {
        write!(out, "<span lang=\"{tag}\" xml:lang=\"{tag}\">")?;
    }
    let ruby = if let Inline::Ruby(reading, _) = &s.role { Some(reading) } else { None };
    // The bases of one word share an element.
    let whole = ruby.is_some() && !nested;
    if whole {
        out.push_str("<ruby>");
    }
    for t in &tags {
        write!(out, "<{t}>")?
    }
    match &s.role {
        _ if set.is_some() => out.push_str(set.unwrap_or_default()),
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
    if tongue.is_some() {
        out.push_str("</span>");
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
        let url = address(span)?;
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
/// The full-width space that the page leaves after a question or an
/// exclamation of Japanese, in place of any space that the author has there.
fn question_spaces(words: &str, after: Option<char>) -> Option<String> {
    use postext_measure::cjk::classes::{CjkClass, cjk_class_of, is_question_mark};
    let asks = |c: char| u16::try_from(c as u32).is_ok_and(is_question_mark);
    if !words.contains(asks) {
        return None;
    }
    let mut out = String::with_capacity(words.len() + 6);
    let mut chars = words.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        let Some(next) = chars.peek().copied().or(after).filter(|_| asks(c)) else { continue };
        let closes = cjk_class_of(next as u32, false) == CjkClass::Closing;
        if !asks(next) && !closes && !matches!(next, '\u{3000}' | '\n' | '\u{2028}') {
            out.push('\u{3000}');
            chars.next_if_eq(&' ');
        }
    }
    Some(out)
}
pub(super) fn leave_link(out: &mut String, open: &mut Option<&str>) {
    if open.take().is_some() {
        out.push_str("</a>");
    }
}
impl Reader<'_> {
    pub(super) fn resolve(&self, destination: Destination<'_>) -> Option<String> {
        match destination {
            Destination::Item(i) => self.included(i).then(|| self.link(i)),
            Destination::Url(url) => Some(url.to_owned()),
        }
    }
    /// The page of a mark of the index whose block begins on a page before it.
    fn marked_page(&self, url: &str) -> Option<String> {
        let key = url.strip_prefix('#').filter(|k| k.starts_with("index-mark-"))?;
        let view = self.book.view;
        let n = view.reference_location(key)?.page;
        let first = self.book.items[self.book.target(key)?].read.id;
        let first = view.locations(first).first()?.page;
        let part = if self.fixed { n } else { *self.book.pages.get(n)? };
        let numbered = self.numbered_pages().any(|p| p.index == n);
        (first < n && numbered).then(|| self.href(part, &format!("page-{}", n + 1)))
    }
    pub(super) fn open_link(&self, out: &mut String, i: usize, k: usize, span: &Span, identify: bool) -> Result<bool> {
        let id = self.book.items[i].read.id;
        let mut note = false;
        let target = match &span.role {
            Inline::Reference(key) => self
                .web_place(key)
                .or_else(|| self.numbered_line(key))
                .or_else(|| self.book.target(key).filter(|&p| self.included(p)).map(|p| self.link(p))),
            Inline::Footnote(key) => {
                note = true;
                self.book.note(id.chapter, key).filter(|&p| self.included(p)).map(|p| self.link(p))
            }
            Inline::Object(kind, n) if &**kind == "conum" && address(span).is_none() => {
                self.book.cited(i, span, n).and_then(|key| self.numbered_line(&key))
            }
            _ => address(span).and_then(|url| match url {
                // The start of the document, wherever the reader is.
                "#" => Some(url.to_owned()),
                _ => self
                    .marked_page(url)
                    .or_else(|| self.web_place(url))
                    .or_else(|| self.numbered_line(url))
                    .or_else(|| self.resolve(self.book.destination(url)?)),
            }),
        };
        let Some(url) = target else { return Ok(false) };
        write!(out, "<a href=\"{}\"", Xml(&url))?;
        if let Some(kind) = Link::of(span) {
            let class = if self.assets.has_links && kind.styled(span) { "link" } else { kind.class() };
            if !class.is_empty() {
                write!(out, " class=\"{class}\"")?;
            }
            if kind == Link::Web && self.web.is_some() {
                out.push_str(" rel=\"noopener noreferrer\"");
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
    /// Go on in the link of the run before, or leave it and enter that of this
    /// one. Return whether the run has a link of its own to close.
    pub(super) fn enter_link<'a>(
        &self,
        out: &mut String,
        open: &mut Option<&'a str>,
        (i, k): (usize, usize),
        span: &'a Span,
        identify: bool,
    ) -> Result<bool> {
        let url = address(span);
        if url.is_some() && *open == url {
            return Ok(false);
        }
        leave_link(out, open);
        let linked = self.open_link(out, i, k, span, identify)?;
        *open = url.filter(|_| linked);
        Ok(linked && url.is_none())
    }
    pub(super) fn page_mark(&self, out: &mut String, page: usize) -> Result<()> {
        let label = self.book.view.page(page).map_or("", |p| &*p.label);
        if label.is_empty() {
            // Its number is all that it says.
            return Ok(());
        }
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
        self.runs(out, i, t, None, breaks, hard)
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
        self.runs(out, i, &t.part(range), Some(first), &here, true)
    }
    /// `first` is the number of the first run in the text of the item, for
    /// some of that text.
    fn runs(
        &self,
        out: &mut String,
        i: usize,
        t: &Text,
        first: Option<usize>,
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
        // A link that the initial opens and the text goes on in.
        let mut continued = None;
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
        // A note leads back to the calls of this text. The cells of a table
        // would repeat their names.
        let named = own || first.is_some();
        let first = first.unwrap_or(0);
        let style = nest::style_of(&self.book, i, own);
        let rules = nest::Rules { style };
        let authored = (own && read.first.generated.is_none()).then_some(read.block);
        let cut = if self.fixed { None } else { nest::cut(t, authored, style) };
        let (t, ids) = cut.as_ref().map_or((t, None), |(t, ids)| (t, Some(ids)));
        let (mut nest, mut levels) = (nest::Nest::within(continued), vec![]);
        // The link of the run, and its start tag when it leads somewhere.
        let (mut link, mut tag) = (None::<nest::Linked>, String::new());
        let mut words = nest::Words::default();
        let stops = style.cjk["spaceAfterQuestion"] == true;
        let mut next = 0;
        for (j, (span, text)) in t.runs().enumerate() {
            let from = next;
            next += text.len();
            let k = first + ids.map_or(j, |ids| ids[j]);
            if link.as_ref().is_none_or(|l| l.runs.end <= j) {
                link = nest::Linked::new(rules, t, j, &t.value[from..])?;
                tag.clear();
                if link.is_some() {
                    self.open_link(&mut tag, i, k, span, false)?;
                }
            }
            if written != 0 && span.range.end <= written {
                continue;
            }
            let word = words.of(t, span);
            // A formula or an object is one thing, and so is a word with its
            // reading: the page mark goes after it.
            let one = matches!(span.role, Inline::Ruby(..) | Inline::Math(_) | Inline::Object(..));
            if marks.peek().is_some_and(|b| b.0 <= span.range.start) {
                // It stands in the passages that go on after it.
                if !self.fixed {
                    levels.clear();
                    rules.levels(span, word, &mut levels)?;
                    if let Some(l) = link.as_ref().filter(|_| !tag.is_empty()) {
                        l.insert(&mut levels, continued == Some(l.at));
                    }
                    nest.stay(out, &levels)?;
                }
                while let Some(&&(at, page)) = marks.peek()
                    && at <= span.range.start
                    && !nest.reading()
                {
                    self.page_mark(out, page)?;
                    marks.next();
                }
            }
            if self.answers() {
                // A control cannot stand in a link.
                let mut control = String::new();
                if self.exercise_span(&mut control, i, k, t, (span, text))? {
                    nest.unlink(out)?;
                    out.push_str(&control);
                    continue;
                }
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
                    levels.clear();
                    if !self.fixed {
                        rules.levels(span, word, &mut levels)?;
                    }
                    if let Some(l) = link.as_ref().filter(|_| !tag.is_empty()) {
                        l.insert(&mut levels, self.fixed || continued == Some(l.at));
                    }
                    let past = nest.leaves_link(&levels);
                    nest.enter(out, &levels, &tag)?;
                    // Emphasis that goes on after a link starts at its word.
                    if past
                        && (span.marks.bold || span.marks.italic)
                        && !span.marks.underline
                        && !span.marks.strike
                        && matches!(span.role, Inline::Text)
                        && limit > unit + 1
                        && text[start..].starts_with(' ')
                    {
                        out.push(' ');
                        start += 1;
                        unit += 1;
                    }
                    let own = address(span).is_none() && self.open_link(out, i, k, span, named)?;
                    let note = own && matches!(span.role, Inline::Footnote(_));
                    if note {
                        out.push_str("<sup>")
                    }
                    while let Some(&&(at, page)) = marks.peek()
                        && at < limit
                        && !one
                    {
                        let len = super::opening::byte(&text[start..], at.saturating_sub(unit))?;
                        if len > 0 {
                            marked(out, span, &text[start..start + len], hard, self.place(i), !self.fixed)?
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
                            let label = super::figures::label_words(words);
                            marked(out, span, label, hard, self.place(i), !self.fixed)?;
                            // Words copied from the page stay apart.
                            out.push_str(if label.len() < words.len() { "</span> " } else { "</span>" });
                        } else {
                            let after = t.value[next - text.len() + end..].chars().next();
                            let spaced = question_spaces(words, after).filter(|_| !self.fixed && stops && !one);
                            let words = spaced.as_deref().unwrap_or(words);
                            let mut from = 0;
                            for (a, b) in if self.fixed { vec![] } else { nest::link_cells(style, span, words) } {
                                if a > from {
                                    marked(out, span, &words[from..a], hard, self.place(i), true)?;
                                }
                                out.push_str("<span class=\"pt-tcy\">");
                                marked(out, span, &words[a..b], hard, self.place(i), true)?;
                                out.push_str("</span>");
                                from = b;
                            }
                            if from == 0 || from < words.len() {
                                let words = &words[from..];
                                if !self.fixed && style.slants(span.marks.italic) {
                                    self.standing(out, i, span, words, hard)?;
                                } else {
                                    marked(out, span, words, hard, self.place(i), !self.fixed)?;
                                }
                            }
                        }
                    }
                    if note {
                        out.push_str("</sup>")
                    }
                    if own {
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
    /// Slanted words, with those in Arabic letters upright as on the page.
    fn standing(&self, out: &mut String, i: usize, span: &Span, words: &str, hard: bool) -> Result<()> {
        let parts = crate::paragraph::stretches(words);
        let whole = matches!(span.role, Inline::Ruby(..) | Inline::Math(_) | Inline::Object(..));
        if whole || !parts.iter().any(|p| p.1) {
            return marked(out, span, words, hard, self.place(i), true);
        }
        let mut set = String::new();
        for (words, stands) in parts {
            if stands {
                set.push_str("<span style=\"font-style:normal\">");
            }
            for (n, line) in words.split(|c| hard && matches!(c, '\n' | '\u{2028}')).enumerate() {
                if n > 0 {
                    set.push_str("<br/>");
                }
                write!(set, "{}", Xml(line))?;
            }
            if stands {
                set.push_str("</span>");
            }
        }
        passage(out, span, Words::Set(&set), hard, self.place(i), true)
    }
    pub(super) fn backlinks(&self, out: &mut String, i: usize) -> Result<()> {
        let back = self.names()[Name::Back as usize];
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
            write!(out, " <a href=\"{target}\" role=\"doc-backlink\" aria-label=\"{back}\">↩︎</a>")?
        }
        Ok(())
    }
}
