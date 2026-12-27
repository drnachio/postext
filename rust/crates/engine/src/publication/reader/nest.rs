//! Passages of the text that hold several runs: highlights, notes in the
//! line, titles, marks beside characters and named styles. One element holds
//! the whole passage, so that its look does not start again at every run.
use super::css::token;
use crate::{
    Inline, ParagraphStyle, Result,
    markup::{Block, Span, Text},
    paragraph::decor::{dotted, eastern, emphasis_mark, marked_by_style},
    publication::cells,
    style::annotations::{
        BOOK, DOTS, FOLD, FOLD_CLOSE, FOLD_OPEN, ISOLATE, KAERI, KUNTEN, MARK, MARK_STYLE, NAME, OKURI, SIDE, TATE,
    },
};
use crate::{source::byte_of, utf16::Utf16 as _};
use std::{borrow::Cow, fmt::Write, ops::Range};

/// What the reader itself adds to the attributes of a run.
const CELL: &str = "postext/cell";
const TERM: &str = "postext/term";
const LONG: &str = "postext/long";

/// The element of a passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Mark,
    Isolate,
    Language,
    Title,
    Note,
    Kunten,
    Name,
    Side,
    Term,
    Short,
    Dots,
    Ruby,
    /// Named styles, small capitals and the direction of the letters.
    Look,
    /// A link, whose tag the reader writes.
    Link,
}

/// A passage that contains a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Level<'a> {
    /// Where it opens in the source. The outer one comes first.
    at: usize,
    pub kind: Kind,
    /// Its classes or what else tells it from its neighbour.
    pub value: Cow<'a, str>,
    /// Text around it, inside the element of a kanbun mark.
    ends: [Cow<'a, str>; 2],
}

/// How the text of an item is annotated.
#[derive(Clone, Copy)]
pub(super) struct Rules<'a> {
    pub style: &'a ParagraphStyle,
}

/// What has no place in the source stands inside the rest.
const LAST: usize = usize::MAX;
const STYLED: usize = LAST - 4;
const TONGUE: usize = LAST - 5;

fn number(s: &str) -> usize {
    s.parse().unwrap_or(0)
}

impl<'a> Rules<'a> {
    /// The passages that contain a run, from the outermost in. `ruby` tells
    /// the readings of one word from those of the next.
    pub fn levels(self, span: &'a Span, ruby: usize, out: &mut Vec<Level<'a>>) -> Result<()> {
        out.clear();
        let style = self.style;
        let rules = style.annotations.as_deref();
        let get = |key: &str| span.attrs.get(key).map(String::as_str);
        let level = |at: usize, kind, value: Cow<'a, str>| Level { at, kind, value, ends: Default::default() };
        if !span.attrs.is_empty() {
            if let Some(id) = get(MARK)
                && let Some(rules) = rules
            {
                let look = rules.marks.style(get(MARK_STYLE).map_or("", str::trim));
                let mut class = String::new();
                if let Some(look) = look {
                    token(&mut class, "pt-mk-", &look.id)?;
                }
                out.push(level(number(id), Kind::Mark, class.into()));
            }
            if let Some((side, at)) = get(ISOLATE).and_then(|v| v.split_once('/')) {
                out.push(level(number(at), Kind::Isolate, side.into()));
            }
            if let Some(tag) = span.passage_language() {
                let at = out.iter().find(|l| l.kind == Kind::Isolate).map_or(TONGUE, |l| l.at);
                out.push(level(at, Kind::Language, tag.into()));
            }
            if let Some(ids) = get(BOOK)
                && let Some(rules) = rules
            {
                for (depth, id) in ids.split('/').enumerate() {
                    let mut one = level(number(id), Kind::Title, if rules.lined { "pt-book" } else { "" }.into());
                    if let Some(last) = rules.titles.len().checked_sub(1) {
                        let (open, close) = &rules.titles[depth.min(last)];
                        one.ends = [Cow::Borrowed(&**open), Cow::Borrowed(&**close)];
                    }
                    out.push(one);
                }
            }
            if let Some(id) = get(FOLD) {
                let mut one = level(number(id), Kind::Note, "pt-warichu".into());
                if let Some(rules) = rules {
                    one.ends = [
                        get(FOLD_OPEN).map_or(Cow::Borrowed(&*rules.enclose.0), Cow::Borrowed),
                        get(FOLD_CLOSE).map_or(Cow::Borrowed(&*rules.enclose.1), Cow::Borrowed),
                    ];
                }
                out.push(one);
            }
            if let Some(id) = get(KUNTEN) {
                let mut one = level(number(id), Kind::Kunten, "pt-kunten".into());
                let mut end = String::new();
                if let Some(s) = get(OKURI).filter(|s| !s.is_empty()) {
                    write!(end, "<span class=\"pt-okuri\">{}</span>", super::Xml(s))?;
                }
                if let Some(s) = get(KAERI).filter(|s| !s.is_empty()) {
                    write!(end, "<span class=\"pt-kaeri\" aria-hidden=\"true\">{}</span>", super::Xml(s))?;
                }
                if get(TATE).is_some_and(|s| s != "false") {
                    end.push_str("<span class=\"pt-tate\" aria-hidden=\"true\">‐</span>");
                }
                one.ends[1] = end.into();
                out.push(one);
            }
            if let Some(id) = get(NAME) {
                out.push(level(number(id), Kind::Name, "pt-proper".into()));
            }
            if let Some(v) = get(SIDE) {
                let mut parts = v.split('/');
                let at = parts.next().map_or(0, number);
                let mut class = String::from("pt-side");
                if let Some(shape @ ("double" | "dotted" | "wavy")) = parts.next() {
                    write!(class, " pt-side-{shape}")?;
                }
                let over = crate::style::highlight::over(parts.next()).unwrap_or(style.writing.vertical());
                if over {
                    class.push_str(" pt-side-over");
                }
                out.push(level(at, Kind::Side, class.into()));
            }
            if let Some(v) = get(DOTS)
                && let Some(rules) = rules
            {
                let (shape, open, over) = emphasis_mark(rules, style.writing.vertical(), v);
                let (fill, side) = (if open { "open" } else { "filled" }, if over { "over" } else { "under" });
                let class = format!("pt-dots pt-dots-{fill}-{} pt-dots-{side}", shape.name());
                out.push(level(LAST - 2, Kind::Dots, class.into()));
            }
            if get(TERM).is_some() {
                let long = get(LONG);
                let kind = if long.is_some() { Kind::Short } else { Kind::Term };
                out.push(level(LAST - 3, kind, long.unwrap_or_default().into()));
            }
        }
        if let Some(look) = marked_by_style(style, span) {
            let mut class = String::new();
            token(&mut class, "pt-mk-", &look.id)?;
            out.push(level(STYLED, Kind::Mark, class.into()));
        }
        if let Inline::Ruby(reading, _) = &span.role {
            let mut one = level(LAST - 1, Kind::Ruby, ruby_class(span, style, reading).into());
            // Two words in a row have the same class.
            one.ends[0] = ruby.to_string().into();
            out.push(one);
        }
        let mut look = String::new();
        let mut add = |class: &str| {
            let gap = if look.is_empty() { "" } else { " " };
            look.push_str(gap);
            look.push_str(class);
        };
        if span.marks.small_caps {
            add("pt-sc");
        }
        let mut cell = 0;
        match &span.role {
            Inline::Mark(name) if get(CELL).is_none() => match name.as_ref() {
                "smallcaps" if !span.marks.small_caps => add("pt-sc"),
                name @ ("tcy" | "upright" | "sideways") => {
                    add(&format!("pt-{name}"));
                    cell = span.range.start + 1;
                }
                _ => (),
            },
            _ if get(CELL).is_some() => {
                add("pt-tcy");
                cell = span.range.start + 1;
            }
            _ => (),
        }
        if let Some(named) = span.marks.character.as_ref().and_then(|_| style.character(span)) {
            let mut class = String::new();
            token(&mut class, "pt-cs-", &named.id)?;
            add(&class);
        }
        if !look.is_empty() {
            let mut one = level(LAST, Kind::Look, look.into());
            one.ends[0] = if cell > 0 { cell.to_string().into() } else { "".into() };
            out.push(one);
        }
        out.sort_by_key(|l| l.at);
        Ok(())
    }
}

/// Runs of a text that share one link, which holds their passages except
/// those that go on beyond it.
pub(super) struct Linked {
    /// Where its first run starts in the text.
    pub at: usize,
    pub runs: Range<usize>,
    /// How many passages hold the link.
    outer: usize,
}

impl Linked {
    /// The link of run `n`, whose words start `rest`. A run that calls a note
    /// or names a reference has one of its own.
    pub fn new<'a>(rules: Rules<'a>, t: &'a Text, n: usize, rest: &str) -> Result<Option<Self>> {
        let Some(runs) = link_runs(t, n, rest) else { return Ok(None) };
        let (mut outer, mut other) = (vec![], vec![]);
        rules.levels(&t.spans[n], 0, &mut outer)?;
        outer.truncate(outer.iter().take_while(|l| l.placed()).count());
        let mut keep = |outer: &mut Vec<Level<'a>>, i: usize| -> Result<()> {
            if !outer.is_empty() {
                rules.levels(&t.spans[i], 0, &mut other)?;
                outer.truncate(outer.iter().zip(&other).take_while(|(a, b)| a == b).count());
            }
            Ok(())
        };
        for i in runs.clone().skip(1) {
            keep(&mut outer, i)?;
        }
        let mut before = outer.clone();
        match runs.start.checked_sub(1) {
            Some(i) => keep(&mut before, i)?,
            None => before.clear(),
        }
        match t.spans.get(runs.end) {
            Some(_) => keep(&mut outer, runs.end)?,
            None => outer.clear(),
        }
        Ok(Some(Self { at: t.spans[runs.start].range.start, runs, outer: outer.len().max(before.len()) }))
    }
    /// The link among the passages of one of its runs.
    pub fn insert(&self, levels: &mut Vec<Level<'_>>, all: bool) {
        levels.insert(if all { 0 } else { self.outer.min(levels.len()) }, Level::link(self.at));
    }
}

/// The runs from `n` on that share its link, with the spaces between them.
/// `rest` is the text from the first of them on.
pub(super) fn link_runs(t: &Text, n: usize, mut rest: &str) -> Option<Range<usize>> {
    let url = address(t.spans.get(n)?)?;
    let same = |i: usize| t.spans.get(i).is_some_and(|s| address(s) == Some(url));
    let mut end = n;
    loop {
        // The words of a run with the link, or of the space after one.
        let Some(span) = t.spans.get(end) else { return Some(n..end) };
        let (words, after) = rest.split_at(byte_of(rest, span.range.len()).unwrap_or(rest.len()));
        if !same(end) && !(same(end + 1) && space(span, words)) {
            return Some(n..end);
        }
        rest = after;
        end += 1;
    }
}

/// Whether a run is a space or a tab that two parts of one link can have
/// between them.
pub(super) fn space(s: &Span, text: &str) -> bool {
    let plain = match &s.role {
        Inline::Text | Inline::Tabs(_) => true,
        Inline::Mark(name) => name.as_ref() == "tab",
        _ => false,
    };
    plain && !text.is_empty() && text.chars().all(|c| c.is_whitespace() && !matches!(c, '\n' | '\u{2028}' | '\u{2029}'))
}

/// The address of the link around a run. A formula has it as an attribute.
pub(super) fn address(s: &Span) -> Option<&str> {
    match s.role {
        Inline::Footnote(_) | Inline::Reference(_) => None,
        Inline::Math(_) => s.attrs.get("href").map(String::as_str),
        _ => s.hyperlink(),
    }
}

fn ruby_class(span: &Span, style: &ParagraphStyle, reading: &str) -> String {
    let side = span.attrs.get("pos").or_else(|| span.attrs.get("position")).map(String::as_str);
    let side = side.or_else(|| style.cjk["ruby"]["position"].as_str());
    let zhuyin = reading.chars().any(|c| matches!(c, '㄀'..='ㄯ' | 'ㆠ'..='ㆿ'));
    let mut class = match side {
        Some("under") => "pt-ruby-under",
        Some("over") => "",
        _ if zhuyin && !style.writing.vertical() => "pt-ruby-right",
        _ => "",
    }
    .to_owned();
    if zhuyin {
        class.push_str(if class.is_empty() { "pt-ruby-zhuyin" } else { " pt-ruby-zhuyin" });
    }
    class
}

/// The passages that are open while the runs of a text are written.
#[derive(Default)]
pub(super) struct Nest<'a> {
    open: Vec<Level<'a>>,
}

impl<'a> Nest<'a> {
    /// The passages after the start tag of a link that is still open.
    pub fn within(link: Option<usize>) -> Self {
        Self { open: link.map(Level::link).into_iter().collect() }
    }
    /// Leave the passages that the next run is not in and enter its own.
    /// `tag` is the start tag of its link.
    pub fn enter(&mut self, out: &mut String, next: &[Level<'a>], tag: &str) -> Result<()> {
        let same = self.stay(out, next)?;
        for l in &next[same..] {
            if l.kind == Kind::Link {
                out.push_str(tag);
            } else {
                l.start(out)?;
            }
            self.open.push(l.clone());
        }
        Ok(())
    }
    /// Leave the passages that the next run is not in. Return how many stay.
    pub fn stay(&mut self, out: &mut String, next: &[Level<'a>]) -> Result<usize> {
        let same = self.open.iter().zip(next).take_while(|(a, b)| a == b).count();
        self.leave(out, same)?;
        Ok(same)
    }
    /// Whether the next run is just past a link and in nothing else.
    pub fn leaves_link(&self, next: &[Level<'a>]) -> bool {
        next.is_empty() && self.open.iter().any(|l| l.kind == Kind::Link)
    }
    /// Whether a word is open whose reading is not complete.
    pub fn reading(&self) -> bool {
        self.open.iter().any(|l| l.kind == Kind::Ruby)
    }
    /// Close passages until only `keep` are open.
    pub fn leave(&mut self, out: &mut String, keep: usize) -> Result<()> {
        while self.open.len() > keep
            && let Some(l) = self.open.pop()
        {
            l.end(out)?;
        }
        Ok(())
    }
    /// Leave the link, for what cannot stand in one.
    pub fn unlink(&mut self, out: &mut String) -> Result<()> {
        let at = self.open.iter().position(|l| l.kind == Kind::Link);
        self.leave(out, at.unwrap_or(self.open.len()))
    }
}

impl<'a> Level<'a> {
    /// The link whose first run starts at `at`.
    fn link(at: usize) -> Self {
        Self { at, kind: Kind::Link, value: Cow::Borrowed(""), ends: Default::default() }
    }
    /// Whether the author opens and closes it at places of the source.
    fn placed(&self) -> bool {
        matches!(
            self.kind,
            Kind::Mark
                | Kind::Isolate
                | Kind::Language
                | Kind::Title
                | Kind::Note
                | Kind::Kunten
                | Kind::Name
                | Kind::Side
        ) && self.at < TONGUE
    }
}

impl Level<'_> {
    fn class(&self) -> String {
        if self.value.is_empty() { String::new() } else { format!(" class=\"{}\"", self.value) }
    }
    fn start(&self, out: &mut String) -> Result<()> {
        match self.kind {
            Kind::Mark => write!(out, "<mark{}>", self.class())?,
            Kind::Isolate => write!(out, "<bdi dir=\"{}\">", self.value)?,
            Kind::Language => write!(out, "<span lang=\"{0}\" xml:lang=\"{0}\">", super::Xml(&self.value))?,
            Kind::Ruby => write!(out, "<ruby{}>", self.class())?,
            Kind::Term => out.push_str("<dfn>"),
            Kind::Short => write!(out, "<abbr title=\"{}\">", super::Xml(&self.value))?,
            Kind::Title | Kind::Note => {
                write!(out, "{}", super::Xml(&self.ends[0]))?;
                if !self.value.is_empty() {
                    write!(out, "<span{}>", self.class())?;
                }
            }
            _ => write!(out, "<span{}>", self.class())?,
        }
        Ok(())
    }
    fn end(&self, out: &mut String) -> Result<()> {
        match self.kind {
            Kind::Mark => out.push_str("</mark>"),
            Kind::Isolate => out.push_str("</bdi>"),
            Kind::Ruby => out.push_str("</ruby>"),
            Kind::Link => out.push_str("</a>"),
            Kind::Term => out.push_str("</dfn>"),
            Kind::Short => out.push_str("</abbr>"),
            Kind::Title | Kind::Note => {
                if !self.value.is_empty() {
                    out.push_str("</span>");
                }
                write!(out, "{}", super::Xml(&self.ends[1]))?;
            }
            // The marks of a character follow it.
            Kind::Kunten => write!(out, "{}</span>", self.ends[1])?,
            _ => out.push_str("</span>"),
        }
        Ok(())
    }
}

/// Counts the words that share a reading. The bases of one word stand
/// together, each with its part of the reading.
#[derive(Default)]
pub(super) struct Words {
    count: usize,
    last: Option<(usize, usize)>,
}

impl Words {
    pub fn of(&mut self, t: &Text, span: &Span) -> usize {
        let Inline::Ruby(_, group) = &span.role else {
            self.last = None;
            return self.count;
        };
        let source = t.original_range(span.range.clone());
        let joins = !group
            && self.last.is_some_and(|(end, last)| {
                end == span.range.start
                    && (source.as_ref().is_some_and(|s| s.start == last) || t.reading_across(span.range.start))
            });
        if !joins {
            self.count += 1;
        }
        self.last = source.filter(|_| !group).map(|s| (span.range.end, s.end));
        self.count
    }
}

/// The text with its runs cut where a glossary term, a cell of vertical text
/// or a dotted character starts and ends, and the original run of each. None
/// when no run is cut.
pub(super) fn cut(t: &Text, block: Option<&Block>, style: &ParagraphStyle) -> Option<(Text, Vec<usize>)> {
    let mut marks: Vec<(Range<usize>, &str, String)> = vec![];
    for a in block.into_iter().flat_map(|b| b.annotations.iter()) {
        if let Some(use_) = a.attrs.get("use")
            && let Some(range) = t.written_at(a.range.start.max(0) as usize..a.range.end.max(0) as usize)
        {
            let long = a.attrs.get("long").filter(|_| use_ == "short");
            marks.push((range.clone(), TERM, String::new()));
            if let Some(long) = long {
                marks.push((range, LONG, long.clone()));
            }
        }
    }
    if style.writing.vertical() && t.value.contains(may_stand) {
        let (region, digits) = cells::settings(&style.cjk);
        for (s, text) in t.runs().filter(|(s, _)| turned(s) && !linked(s)) {
            for (a, b) in cells::upright(text, region, digits) {
                let unit = |n: usize| s.range.start + units(&text[..n]);
                marks.push((unit(a)..unit(b), CELL, String::new()));
            }
        }
    }
    if t.spans.iter().any(|s| dotted(style, s)) {
        for (s, text) in t.runs().filter(|(s, _)| dotted(style, s) && !s.attrs.contains_key(DOTS)) {
            let mut at = s.range.start;
            for piece in pieces(text) {
                let end = at + units(piece);
                if piece.starts_with(eastern) {
                    marks.push((at..end, DOTS, String::new()));
                }
                at = end;
            }
        }
    }
    if marks.is_empty() {
        return None;
    }
    let mut edges: Vec<usize> = marks.iter().flat_map(|(r, ..)| [r.start, r.end]).collect();
    edges.sort_unstable();
    edges.dedup();
    let (mut spans, mut ids) = (vec![], vec![]);
    for (i, s) in t.spans.iter().enumerate() {
        let mut at = s.range.start;
        // An object has one unit and is never cut.
        let inner = edges.iter().copied().filter(|e| s.range.start < *e && *e < s.range.end);
        for end in inner.chain([s.range.end]) {
            let mut one = s.clone();
            one.range = at..end;
            // The call of a note stands after the word.
            let note = matches!(s.role, Inline::Footnote(_));
            let inside = |r: &Range<usize>| !note && r.start <= at && end <= r.end && at < end;
            for (_, key, value) in marks.iter().filter(|(r, ..)| inside(r)) {
                one.attrs.insert((*key).into(), value.clone());
            }
            spans.push(one);
            ids.push(i);
            at = end;
        }
    }
    let mut out = t.clone();
    out.spans = spans.into();
    Some((out, ids))
}

/// Whether a character can share an upright cell with others.
fn may_stand(c: char) -> bool {
    c.is_ascii_digit() || "!?！？‼⁇⁈⁉".contains(c)
}
/// Text whose direction the author leaves to the rules.
fn turned(s: &Span) -> bool {
    match &s.role {
        Inline::Text | Inline::Link(_) | Inline::Footnote(_) | Inline::Reference(_) => true,
        Inline::Mark(name) => !matches!(name.as_ref(), "tcy" | "upright" | "sideways"),
        _ => false,
    }
}
fn linked(s: &Span) -> bool {
    matches!(s.role, Inline::Footnote(_) | Inline::Reference(_)) || s.hyperlink().is_some()
}

/// The upright cells in the words of a link, which stay in one element.
pub(super) fn link_cells(style: &ParagraphStyle, s: &Span, text: &str) -> Vec<(usize, usize)> {
    if !style.writing.vertical() || !text.contains(may_stand) || !linked(s) || !turned(s) {
        return vec![];
    }
    let (region, digits) = cells::settings(&style.cjk);
    cells::upright(text, region, digits)
}

/// The text in pieces of one script or the other.
fn pieces(mut rest: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let first = eastern(rest.chars().next()?);
        let (piece, next) = rest.split_at(rest.find(|c| eastern(c) != first).unwrap_or(rest.len()));
        rest = next;
        Some(piece)
    })
}
fn units(s: &str) -> usize {
    s.utf16_len()
}

/// Every passage of a text of an item.
pub(super) fn levels(book: &super::Book<'_>, i: usize, t: &Text, mut each: impl FnMut(&Level<'_>)) -> Result<()> {
    let read = &book.items[i].read;
    let own = read.text.is_some_and(|value| std::ptr::eq(value, t));
    let style = style_of(book, i, own);
    let authored = (own && read.first.generated.is_none()).then_some(read.block);
    let cut = cut(t, authored, style);
    let t = cut.as_ref().map_or(t, |(t, _)| t);
    let (mut list, mut words) = (vec![], Words::default());
    for (span, text) in t.runs() {
        Rules { style }.levels(span, words.of(t, span), &mut list)?;
        list.iter().for_each(&mut each);
        if !link_cells(style, span, text).is_empty() {
            each(&Level { at: 0, kind: Kind::Look, value: "pt-tcy".into(), ends: Default::default() });
        }
    }
    Ok(())
}

/// The style of the text of an item, or of the words beside it.
pub(super) fn style_of<'a>(book: &super::Book<'a>, i: usize, own: bool) -> &'a ParagraphStyle {
    let view = book.view;
    view.paragraph_style(book.items[i].read.id).filter(|_| own).unwrap_or(&view.styles().body)
}
