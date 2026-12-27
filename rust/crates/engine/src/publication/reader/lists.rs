//! Lists that the book writes itself: contents, glossary, index and
//! bibliography, and the definitions beside the text.
use super::{Reader, Xml};
use crate::utf16::Utf16 as _;
use crate::{
    Result,
    markup::Text,
    vdt::{ContentsEntry, Fragment, GeneratedKind, IndexEntry},
};
use std::{fmt::Write, ops::Range};

fn units(s: &str) -> usize {
    s.utf16_len()
}

/// A list with an element around its rows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum List {
    Contents,
    /// Figures, tables or films, by the name that EPUB has for the list.
    Resources(&'static str),
    Glossary,
}

impl List {
    pub fn close(self) -> &'static str {
        match self {
            Self::Contents | Self::Resources(_) => "</ol></nav>\n",
            Self::Glossary => "</dl></section>\n",
        }
    }
}

/// The class of a paragraph that the book writes.
pub(super) fn class(f: &Fragment) -> Option<&'static str> {
    match f.generated.as_ref()?.kind {
        GeneratedKind::BibliographyHeading => Some("pt-bib-title"),
        GeneratedKind::BibliographyEntry(_) => Some("pt-bib"),
        GeneratedKind::Definition(_) => Some("pt-margin-gloss"),
        GeneratedKind::Contents(ref entry) if entry.level == 0 => Some("pt-toc-part"),
        _ => None,
    }
}

/// The name that EPUB has for a list of a type of resources, or none.
fn resources(kind: &str) -> &'static str {
    match kind {
        "table" => "lot",
        "video" => "lov",
        "figure" | "picture" | "illustration" | "plate" | "map" | "photo" => "loi",
        _ => "",
    }
}

impl Reader<'_> {
    /// The list that has an item in one of its rows.
    pub(super) fn list_of(&self, i: usize) -> Option<List> {
        match &self.book.items[i].read.first.generated.as_ref()?.kind {
            GeneratedKind::Contents(entry) => Some(match &entry.resource {
                Some(id) => List::Resources(self.resource_list(entry, id)),
                // The heading of the chapter of some figures is one more row.
                None => self.neighbour(i).map_or(List::Contents, List::Resources),
            }),
            GeneratedKind::Glossary(_) => Some(List::Glossary),
            _ => None,
        }
    }
    /// The type of the first resource after a row of the same list.
    fn neighbour(&self, i: usize) -> Option<&'static str> {
        let own = self.book.items[i].read.id;
        let same = self.book.items.get(i + 1..)?.iter().take_while(|item| item.read.id == own);
        same.filter_map(|item| item.read.first.contents_entry())
            .find_map(|entry| Some(self.resource_list(entry, entry.resource.as_deref()?)))
    }
    /// The type is that of the resource, or of the table that stands in the
    /// text where the row leads.
    fn resource_list(&self, entry: &ContentsEntry, id: &str) -> &'static str {
        let view = self.book.view;
        let doc = view.document();
        let block = view.chapter(entry.target.chapter).and_then(|c| c.block(entry.target.index));
        let own = block.filter(|b| matches!(&b.kind, crate::BlockKind::Resource(key) if **key == *id));
        let spec = own.and_then(|b| doc.block_resource(b));
        let of = |v: &serde_json::Value| resources(v["typeId"].as_str().unwrap_or("figure"));
        spec.as_deref().map(of).or_else(|| doc.resource(id).map(|r| of(r.metadata()))).unwrap_or_default()
    }
    pub(super) fn list_start(&self, out: &mut String, list: List) -> Result<()> {
        match list {
            List::Contents => out.push_str("<nav role=\"doc-toc\" class=\"pt-toc\"><ol>"),
            List::Resources("") => out.push_str("<nav class=\"pt-toc pt-list\"><ol>"),
            List::Resources(kind) => write!(out, "<nav{} class=\"pt-toc pt-list\"><ol>", self.kind(kind))?,
            List::Glossary => {
                write!(out, "<section{} role=\"doc-glossary\" class=\"pt-glossary\">", self.kind("glossary"))?;
                out.push_str("<dl class=\"pt-gls\">\n");
            }
        }
        Ok(())
    }

    /// A row of such a list. False for any other text.
    pub(super) fn listed(&self, out: &mut String, i: usize, t: &Text) -> Result<bool> {
        let Some(generated) = self.book.items[i].read.first.generated.as_deref() else { return Ok(false) };
        match &generated.kind {
            GeneratedKind::Contents(entry) => self.contents_row(out, i, t, entry)?,
            GeneratedKind::Glossary(_) => self.term(out, i, t)?,
            GeneratedKind::Index(entry) => self.index_row(out, i, t, entry)?,
            GeneratedKind::Definition(_) => {
                out.push_str("<aside");
                self.attributes(out, i)?;
                out.push_str("><p>");
                self.inline(out, i, t, &self.book.items[i].breaks, true)?;
                out.push_str("</p></aside>\n");
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The numbers of the pages stay in print.
    fn contents_row(&self, out: &mut String, i: usize, t: &Text, entry: &ContentsEntry) -> Result<()> {
        let title = |whole: &'_ str| -> usize {
            let cut = |s: &str, tail: Option<&str>, gap: char| {
                let tail = tail.filter(|s| !s.is_empty())?;
                Some(s.strip_suffix(tail)?.strip_suffix(gap)?.len())
            };
            let at = cut(whole, entry.subtitle.as_deref(), '\n').unwrap_or(whole.len());
            cut(&whole[..at], entry.label.as_deref(), ' ').unwrap_or(at)
        };
        let title = units(&t.value[..title(&t.value)]);
        out.push_str("<li");
        self.attributes(out, i)?;
        out.push('>');
        if !entry.number.is_empty() {
            write!(out, r#"<span class="pt-lbl">{}</span> "#, Xml(&entry.number))?;
        }
        let linked = self.contents_link(out, i)?;
        self.part_of(out, i, t, 0..title, &mut &self.book.items[i].breaks[..], usize::MAX)?;
        if linked {
            out.push_str("</a>");
        }
        if let Some(subtitle) = entry.subtitle.as_deref().filter(|s| !s.is_empty()) {
            write!(out, "<br/><span class=\"pt-toc-subtitle\">{}</span>", Xml(subtitle))?;
        }
        out.push_str("</li>\n");
        Ok(())
    }

    fn term(&self, out: &mut String, i: usize, t: &Text) -> Result<()> {
        let config = self.book.view.document().config();
        let separator = config["glossary"]["separator"].as_str().unwrap_or("\u{2002}");
        let mut runs = t.runs();
        let after = if separator.is_empty() {
            runs.find(|(s, _)| !s.marks.bold)
        } else {
            runs.find(|(_, text)| *text == separator)
        };
        let end = after.map_or(t.units(), |(s, _)| s.range.start);
        let mut breaks = &self.book.items[i].breaks[..];
        write!(out, "<div><dt{}", self.kind("glossterm"))?;
        self.attributes(out, i)?;
        out.push_str("><dfn>");
        self.part_of(out, i, t, 0..end, &mut breaks, end.max(1))?;
        write!(out, "</dfn></dt><dd{}>", self.kind("glossdef"))?;
        self.part_of(out, i, t, end..t.units(), &mut breaks, usize::MAX)?;
        out.push_str("</dd></div>\n");
        Ok(())
    }

    /// The head of a group and each term have paragraphs of their own.
    fn index_row(&self, out: &mut String, i: usize, t: &Text, entry: &IndexEntry) -> Result<()> {
        let mut breaks = &self.book.items[i].breaks[..];
        let head = entry.head.as_ref().map(|h| (0..units(h), None));
        let terms = entry.terms.iter().map(|t| (t.range.clone(), Some(t.level)));
        let parts: Vec<(Range<usize>, Option<usize>)> = head.into_iter().chain(terms).collect();
        for (n, (range, level)) in parts.iter().enumerate() {
            // The row is known by its first term.
            if let Some(level) = level {
                write!(out, "<p class=\"pt-index-entry")?;
                if *level > 0 {
                    write!(out, " pt-index-l{level}")?;
                }
                out.push('"');
                if n == usize::from(entry.head.is_some()) {
                    write!(out, " id=\"{}\"", self.book.items[i].key)?;
                }
                out.push('>');
            } else {
                out.push_str("<p class=\"pt-index-group\">");
            }
            let next = parts.get(n + 1).map_or(usize::MAX, |(r, _)| r.start);
            self.part_of(out, i, t, range.clone(), &mut breaks, next)?;
            out.push_str("</p>\n");
        }
        Ok(())
    }
}
