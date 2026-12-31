use super::{Reader, Xml, lists::List};
use crate::{
    Page, Result,
    math::numbering::heading_style,
    publication::book::words,
    vdt::{ContentsEntry, GeneratedKind},
};
use std::{collections::BTreeMap, fmt::Write, sync::LazyLock};

pub(super) struct Target {
    /// The item that the entry goes to, unless the book is empty.
    #[cfg_attr(not(feature = "course"), allow(dead_code))]
    pub item: Option<usize>,
    pub level: usize,
    pub title: String,
    pub href: String,
}
/// The words that a book says of its own parts.
#[derive(Clone, Copy)]
pub(super) enum Name {
    Contents,
    Pages,
    Landmarks,
    Start,
    Cover,
    Index,
    Bibliography,
    Loi,
    Lot,
    Lov,
    Back,
}

impl Name {
    const COUNT: usize = Self::Back as usize + 1;
    /// The word for a kind of place.
    fn of(kind: &str) -> Self {
        match kind {
            "cover" => Self::Cover,
            "toc" => Self::Contents,
            "loi" => Self::Loi,
            "lot" => Self::Lot,
            "lov" => Self::Lov,
            "bibliography" => Self::Bibliography,
            "index" => Self::Index,
            _ => Self::Start,
        }
    }
}

/// The words for a language, by its script where it has two, and in English
/// for any other.
fn words_in(tag: &str) -> &'static [&'static str; Name::COUNT] {
    type Row = [&'static str; Name::COUNT];
    static ROWS: LazyLock<BTreeMap<&str, Row>> = LazyLock::new(|| {
        let row = |line: &'static str| {
            let mut cells = line.split('\t');
            Some((cells.next()?, cells.collect::<Vec<_>>().try_into().ok()?))
        };
        include_str!("nav_words.tsv").lines().filter_map(row).collect()
    });
    let tag = tag.to_ascii_lowercase();
    let mut parts = tag.split(['-', '_']);
    let key = match parts.next().unwrap_or_default() {
        "bs" | "sh" => "sr-latn",
        "sr" if parts.any(|p| p == "latn") => "sr-latn",
        "no" => "nb",
        main => main,
    };
    ROWS.get(key).unwrap_or(&ROWS["en"])
}

impl Reader<'_> {
    /// The words of the navigation, in the order of [Name].
    pub(super) fn names(&self) -> &'static [&'static str; Name::COUNT] {
        words_in(&self.book.meta.language)
    }
    pub(super) fn toc(&self) -> Vec<Target> {
        let mut out = vec![];
        let settings = &self.book.view.styles().settings;
        let depth = settings["toc"]["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["level"].as_u64())
            .fold(3, u64::max);
        for (c, range) in self.book.chapters.iter().enumerate() {
            let mut parts = self.part_titles(c);
            for i in range.clone() {
                let item = &self.book.items[i];
                for part in parts.remove(&i).into_iter().flatten() {
                    let href = self.nav_link(self.part(i), &part.key);
                    out.push(Target { level: 0, title: part.label(), href, item: Some(i) });
                }
                let Some(level) = item.outline_level() else { continue };
                let Some(t) = item.read.text else { continue };
                let title = words(&t.value);
                if title.is_empty() {
                    continue;
                }
                let left_out = match heading_style(item.read.block, settings) {
                    // A plate set as a heading is not in the outline.
                    Some((_, s)) if self.fixed => level == 1 && s["runningChapter"] == false && s["toc"] == false,
                    Some((_, s)) => level > 0 && s["toc"] == false,
                    None => false,
                };
                if left_out || !self.fixed && (u64::from(level) > depth || self.book.spread_half(i)) {
                    continue;
                }
                let href = self.nav_link(self.part(i), &item.key);
                out.push(Target { item: Some(i), level: usize::from(level), title, href });
            }
        }
        // A story can jump to a later chapter's frame. Only a fixed
        // EPUB has a spine of physical pages. Within each page the
        // copy follows item order, so preserve ties (including parts).
        if self.fixed && self.epub {
            out.sort_by_key(|t| t.item.map(|i| self.part(i)));
        }
        // Establish nesting in reading order, after moving the headings.
        // A part may introduce a run of separate Markdown chapters.
        let mut chapter = None;
        let mut under_part = false;
        let mut stack = vec![];
        for entry in &mut out {
            let current = entry.item.map(|i| self.book.items[i].read.id.chapter);
            if self.fixed && chapter != current {
                stack.clear();
                if under_part {
                    stack.push(0);
                }
                chapter = current;
            }
            while stack.last().is_some_and(|&n| n >= entry.level) {
                stack.pop();
            }
            under_part |= entry.level == 0;
            stack.push(entry.level);
            entry.level = stack.len();
        }
        // Only headings and parts have an entry. A list without entries is
        // not valid, so a book without headings has its own title.
        if out.is_empty() && self.count() > 0 {
            out.push(Target {
                item: None,
                title: self.book.meta.title.clone(),
                level: 1,
                href: match (self.epub, self.fixed) {
                    (true, _) => self.path(0),
                    (_, true) => "#page-1".into(),
                    _ => "#chapter-1".into(),
                },
            });
        }
        out
    }
    pub(super) fn page_target(&self, n: usize) -> String {
        self.nav_link(if self.fixed { n } else { self.book.pages[n] }, &format!("page-{}", n + 1))
    }
    /// The pages that have a number to go to. A page can say that it has none.
    pub(super) fn numbered_pages(&self) -> impl Iterator<Item = &Page> {
        self.book.view.pages().filter(|p| self.count() > 0 && !p.label.is_empty())
    }
    /// The first row of each list and the first entry of the index and of
    /// the bibliography, in the order in which 1.x names them.
    pub(super) fn landmark_items(&self) -> impl Iterator<Item = (&'static str, usize)> {
        let mut found = BTreeMap::new();
        for (i, item) in self.book.items.iter().enumerate() {
            let Some(generated) = item.read.first.generated.as_ref() else { continue };
            let (order, kind) = match generated.kind {
                GeneratedKind::Contents(_) => match self.list_of(i) {
                    Some(List::Resources("")) | None => continue,
                    Some(List::Resources(kind)) => (1, kind),
                    _ => (0, "toc"),
                },
                GeneratedKind::BibliographyHeading | GeneratedKind::BibliographyEntry(_) => (3, "bibliography"),
                GeneratedKind::Index(_) => (4, "index"),
                _ => continue,
            };
            found.entry(kind).or_insert((order, i));
        }
        let mut found: Vec<_> = found.into_iter().map(|(kind, at)| (at, kind)).collect();
        found.sort_unstable();
        found.into_iter().map(|((_, i), kind)| (kind, i))
    }
    /// Where the text begins: the first heading that is not of a part, or
    /// the first page or chapter.
    fn start(&self) -> String {
        let own = |i: &usize| self.book.items[*i].outline_level().is_some_and(|n| n > 0);
        // A part has no file of its own, as it has in 1.x.
        let opens = || self.book.items.iter().find_map(|item| item.outline_level()) == Some(0);
        let part = !self.fixed && (opens() || !self.part_titles(0).is_empty());
        let mut items = 0..self.book.items.len();
        let first =
            if self.fixed && self.epub { items.filter(own).min_by_key(|&i| self.part(i)) } else { items.find(own) };
        match first.filter(|_| self.fixed || part) {
            Some(i) => self.nav_link(self.part(i), &self.book.items[i].key),
            None => self.path(0),
        }
    }
    fn landmarks(&self, out: &mut String, cover: bool) -> Result<()> {
        let names = self.names();
        write!(
            out,
            "<nav epub:type=\"landmarks\" id=\"landmarks\" hidden=\"hidden\"><h2>{}</h2><ol>",
            names[Name::Landmarks as usize]
        )?;
        let mut mark = |kind: &str, href: &str| {
            write!(out, "<li><a epub:type=\"{kind}\" href=\"{href}\">{}</a></li>", names[Name::of(kind) as usize])
        };
        if cover {
            mark("cover", self.cover_path())?;
        } else if self.fixed {
            mark("cover", &self.path(0))?;
        }
        let mut start = Some(self.start());
        for (kind, i) in self.landmark_items() {
            if matches!(kind, "bibliography" | "index")
                && let Some(start) = start.take()
            {
                mark("bodymatter", &start)?;
            }
            mark(kind, &self.nav_link(self.part(i), &self.book.items[i].key))?;
        }
        if let Some(start) = start {
            mark("bodymatter", &start)?;
        }
        out.push_str("</ol></nav>\n");
        Ok(())
    }
    /// The lists of figures, tables and films that the book prints.
    fn resource_lists(&self, out: &mut String) -> Result<()> {
        for (kind, first) in self.landmark_items().filter(|(kind, _)| matches!(*kind, "loi" | "lot" | "lov")) {
            let mut rows = String::new();
            let block = self.book.items[first].read.id;
            for (i, item) in self.book.items.iter().enumerate().skip(first) {
                if item.read.id != block || self.list_of(i) != Some(List::Resources(kind)) {
                    continue;
                }
                let Some(GeneratedKind::Contents(entry)) = item.read.first.generated.as_ref().map(|g| &g.kind) else {
                    continue;
                };
                // The rows of the chapters only part the list.
                let ContentsEntry { number, title, resource: Some(resource), .. } = &**entry else { continue };
                let Some(target) = self.book.contents_target(i) else { continue };
                let name = words(&format!("{number} {title}"));
                let name = if name.is_empty() { resource.as_ref() } else { name.as_str() };
                let href = self.nav_link(self.part(target), &self.book.items[target].key);
                write!(rows, "<li><a href=\"{href}\">{}</a></li>", Xml(name))?;
            }
            if !rows.is_empty() {
                writeln!(
                    out,
                    "<nav epub:type=\"{kind}\" id=\"{kind}\" hidden=\"hidden\"><h2>{}</h2><ol>{rows}</ol></nav>",
                    self.names()[Name::of(kind) as usize]
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn navigation(&self, out: &mut String, cover: bool) -> Result<()> {
        let names = self.names();
        let title = names[Name::Contents as usize];
        // The page of an HTML book has a title of its own.
        let rank = if self.epub { 1 } else { 2 };
        write!(out, "<nav{} id=\"toc\" role=\"doc-toc\"><h{rank}>{title}</h{rank}>", self.kind("toc"))?;
        let mut depth = 0;
        for t in self.toc() {
            if t.level > depth {
                out.push_str("<ol>")
            } else {
                for _ in t.level..depth {
                    out.push_str("</li></ol>")
                }
                out.push_str("</li>")
            }
            write!(out, "<li><a href=\"{}\">{}</a>", t.href, Xml(&t.title))?;
            depth = t.level;
        }
        for _ in 0..depth {
            out.push_str("</li></ol>")
        }
        out.push_str("</nav>\n");
        if self.epub {
            self.landmarks(out, cover)?;
            self.resource_lists(out)?;
        }
        if self.numbered_pages().next().is_some() {
            write!(
                out,
                "<nav{} id=\"page-list\" hidden=\"hidden\" role=\"doc-pagelist\"><h2>{}</h2><ol>",
                self.kind("page-list"),
                names[Name::Pages as usize]
            )?;
            for p in self.numbered_pages() {
                write!(out, "<li><a href=\"{}\">{}</a></li>", self.page_target(p.index), Xml(&p.label))?
            }
            out.push_str("</ol></nav>\n")
        }
        Ok(())
    }
    pub(super) fn ncx(&self) -> Result<String> {
        let entries = self.toc();
        let levels = entries.iter().map(|t| t.level).max().unwrap_or(1);
        let m = &self.book.meta;
        let pages: Vec<_> = self.numbered_pages().collect();
        let count = pages.len();
        let mut s = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1" xml:lang="{}"><head>
<meta name="dtb:uid" content="{}"/><meta name="dtb:depth" content="{levels}"/>
<meta name="dtb:totalPageCount" content="{count}"/><meta name="dtb:maxPageNumber" content="{count}"/></head>
<docTitle><text>{}</text></docTitle>"#,
            Xml(&m.language),
            Xml(&m.identifier),
            Xml(&m.title)
        );
        for name in m.creators.iter().filter(|s| !s.trim().is_empty()) {
            write!(s, "<docAuthor><text>{}</text></docAuthor>", Xml(name.trim()))?;
        }
        s.push_str("<navMap>");
        // Two entries for the same place share their turn.
        let mut turns = BTreeMap::new();
        let mut turn = |href: &str| {
            let next = turns.len() + 1;
            *turns.entry(href.to_owned()).or_insert(next)
        };
        let mut depth = 0;
        for (i, t) in entries.into_iter().enumerate() {
            while depth >= t.level {
                s.push_str("</navPoint>");
                depth -= 1
            }
            let n = i + 1;
            write!(
                s,
                r#"<navPoint id="n{n}" playOrder="{}"><navLabel><text>{}</text></navLabel><content src="{}"/>"#,
                turn(&t.href),
                Xml(&t.title),
                t.href
            )?;
            depth = t.level;
        }
        for _ in 0..depth {
            s.push_str("</navPoint>")
        }
        s.push_str("</navMap>");
        if !pages.is_empty() {
            write!(s, "<pageList><navLabel><text>{}</text></navLabel>", self.names()[Name::Pages as usize])?;
            for (i, p) in pages.into_iter().enumerate() {
                let n = i + 1;
                let href = self.page_target(p.index);
                let kind = if p.label.bytes().all(|b| b.is_ascii_digit()) { "normal" } else { "front" };
                write!(
                    s,
                    r#"<pageTarget id="pt{n}" type="{kind}" value="{n}" playOrder="{}"><navLabel><text>{}</text></navLabel><content src="{href}"/></pageTarget>"#,
                    turn(&href),
                    Xml(&p.label)
                )?;
            }
            s.push_str("</pageList>");
        }
        s.push_str("</ncx>");
        Ok(s)
    }
}
