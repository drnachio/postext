//! Borrow the native reading order once. All targets use the same
//! destinations, cross-chapter labels and note backlinks.
mod heading;
mod numbered;
use super::{ExportOptions, Metadata};
use crate::{
    BlockId, BlockKind, CancellationToken, Error, Inline, ReadingItem, Result, Snapshot,
    vdt::{Fragment, Location, Object, Role, passages::Passage},
};
pub(super) use heading::Destination;
pub(super) use numbered::Numbers;
use std::{collections::BTreeMap, ops::Range};
/// The words of a title on one line. A formula or a chip has none, and its
/// place would show as a box in a list of contents. The wide space of an
/// East Asian title is a sign of its own.
pub(super) fn words(title: &str) -> String {
    let space = |c: char| c.is_whitespace() && c != '\u{3000}' || matches!(c, '\u{fffc}' | '\u{e1a0}');
    title.split(space).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").trim().to_owned()
}
pub(super) struct Item<'a> {
    pub read: ReadingItem<'a>,
    pub key: String,
    pub breaks: Vec<(usize, usize)>,
    /// Rows of a table that stand on the pages. Only a tagged PDF asks.
    #[cfg_attr(not(feature = "pdf"), allow(dead_code))]
    pub rows: usize,
    pub backlinks: Vec<Back>,
}
impl Item<'_> {
    /// Parts are the root of a division in navigation, while both a
    /// part and the chapter it introduces are top-level content headings.
    pub fn outline_level(&self) -> Option<u8> {
        let Role::Heading(level) = self.read.first.role else { return None };
        if matches!(&self.read.block.kind, BlockKind::Begin(name) if &**name == "part") { Some(0) } else { Some(level) }
    }
}

pub(super) struct Back {
    pub item: usize,
    pub span: usize,
}
pub(super) struct Book<'a> {
    pub view: &'a Snapshot,
    pub meta: Metadata,
    pub items: Vec<Item<'a>>,
    pub chapters: Vec<Range<usize>>,
    pub pages: Vec<usize>,
    pub titles: Vec<String>,
    /// Only a reflowable target asks: pages have the measured styles.
    pub passages: BTreeMap<BlockId, Passage<'a>>,
    blocks: BTreeMap<BlockId, usize>,
    objects: BTreeMap<&'a str, usize>,
    // The ordinal belongs to one generating directive. A bibliography
    // and a contents list can also share the same source address.
    generated: BTreeMap<(BlockId, u8, usize), usize>,
    listings: numbered::Listings,
    pictures: BTreeMap<Location, usize>,
    calls: BTreeMap<(usize, usize), usize>,
    notes: BTreeMap<(usize, &'a str), usize>,
}
/// Every place of a table, which may have been cut, and the rows in them.
fn table_places(view: &Snapshot, read: &ReadingItem<'_>, out: &mut Vec<Location>) -> usize {
    out.clear();
    out.push(read.location);
    let part = |f: &Fragment| match f.object.as_deref() {
        Some(Object::Table(t)) => t.part.clone(),
        _ => None,
    };
    if read.first.comic().is_some_and(|c| c.spread().is_some()) {
        // The other half of a spread.
        let mine = |at: &Location| view.fragment(*at).and_then(Fragment::comic).is_some_and(|c| c.spread().is_some());
        out.extend(view.locations(read.id).iter().filter(|at| **at != read.location && mine(at)));
        return 0;
    }
    let Some(mut last) = part(read.first) else {
        return match read.first.object.as_deref() {
            Some(Object::Table(t)) => t.rows,
            _ => 0,
        };
    };
    for &at in view.locations(read.id).iter().skip_while(|at| **at != read.location).skip(1) {
        if !last.continues {
            break;
        }
        if let Some(f) = view.fragment(at).filter(|f| f.anchor == read.first.anchor)
            && let Some(p) = part(f).filter(|p| p.start == last.end)
        {
            out.push(at);
            last = p;
        }
    }
    last.end
}

impl<'a> Book<'a> {
    pub fn new(view: &'a Snapshot, options: &ExportOptions, cancel: &CancellationToken) -> Result<Self> {
        let meta = options.metadata.resolve(view)?;
        let mut items = vec![];
        let mut blocks = BTreeMap::new();
        let mut objects = BTreeMap::new();
        let mut generated = BTreeMap::new();
        let mut pictures = BTreeMap::new();
        let mut calls = BTreeMap::new();
        let mut notes = BTreeMap::new();
        let mut first = vec![None; view.page_count()];
        // The notes stand after the text, so a page starts at one only when
        // it has nothing else.
        let mut feet = first.clone();
        let mut parts = vec![];
        let mut order: Vec<_> = view.reading_order().collect();
        // The clues of a crossword are sorted into those across and down.
        for e in view.exercises().all().iter().filter(|e| e.kind == crate::exercises::Kind::Crossword) {
            let from = order.partition_point(|r| r.id <= e.start);
            let to = order.partition_point(|r| (r.id.chapter, r.id.index) < (e.start.chapter, e.end));
            order[from.min(to)..to].sort_by_key(|r| r.location);
        }
        for mut read in order {
            cancel.check()?;
            // A title that prints nothing still has its number.
            read.text = read.first.title.as_deref().or(read.text);
            if pictures.contains_key(&read.location) {
                // The second half of a spread is read with the first.
                continue;
            }
            let n = items.len();
            let id = read.id;
            let mut rows = 0;
            let name = if read.first.object.is_some() {
                rows = table_places(view, &read, &mut parts);
                pictures.extend(parts.iter().map(|&at| (at, n)));
                if let Some(key) = read.first.anchor.as_deref() {
                    objects.entry(key).or_insert(n);
                }
                format!("o{}", n + 1)
            } else if let Some(g) = read.first.generated.as_ref() {
                let list = read.first.list();
                generated.insert((id, list, g.ordinal), n);
                if let Some(key) = read.first.anchor.as_deref() {
                    objects.entry(key).or_insert(n);
                }
                if let Role::Note(k) = &read.first.role {
                    notes.insert((id.chapter, k.as_ref()), n);
                }
                match list {
                    0 => format!("g{}", g.ordinal + 1),
                    _ => {
                        let name = ["toc", "idx", "gls", "def"][usize::from(list) - 1];
                        format!("{name}{}b{}e{}", id.chapter + 1, id.index + 1, g.ordinal + 1)
                    }
                }
            } else {
                blocks.insert(id, n);
                if let Role::Note(k) = &read.first.role {
                    notes.insert((id.chapter, k.as_ref()), n);
                }
                format!("c{}b{}", id.chapter + 1, id.index + 1)
            };
            let has_calls = read.text.is_some_and(|t| t.spans.iter().any(|s| matches!(s.role, Inline::Footnote(_))));
            // Large lists share a block. Looking up the entire list for
            // every single-fragment row would make export quadratic.
            let places = if read.first.generated.is_some() && read.first.last {
                std::slice::from_ref(&read.location)
            } else {
                view.locations(id)
            };
            for &loc in places {
                let Some(f) = view.fragment(loc) else { continue };
                if f.generated.as_ref().map(|g| g.ordinal) != read.first.generated.as_ref().map(|g| g.ordinal)
                    || f.list() != read.first.list()
                {
                    continue;
                }
                if f.object.is_some() != read.first.object.is_some() || f.object.is_some() && !parts.contains(&loc) {
                    continue;
                }
                if has_calls && let Some(t) = read.text {
                    for j in f.lines.iter().flat_map(|l| l.line.runs.iter()).filter_map(|r| r.span) {
                        let j = j as usize;
                        if t.spans.get(j).is_some_and(|s| matches!(s.role, Inline::Footnote(_))) {
                            calls.entry((n, j)).or_insert(loc.page);
                        }
                    }
                }
                if f.callout.is_some() && f.first_line != 0 {
                    continue;
                }
                let at = f
                    .lines
                    .iter()
                    .find(|line| line.role != crate::vdt::LineRole::Marker)
                    .map_or(0, |l| l.line.plain.start);
                let start = if matches!(read.first.role, Role::Note(_)) { &mut feet } else { &mut first };
                start[loc.page].get_or_insert((n, at));
            }
            items.push(Item { read, key: name, breaks: vec![], rows, backlinks: vec![] });
        }
        let mut chapters = vec![];
        let mut titles = vec![];
        let mut start = 0;
        for (c, chapter) in view.document().chapters().enumerate() {
            let end = start + items[start..].partition_point(|i| i.read.id.chapter == c);
            let name = items[start..end]
                .iter()
                .find(|i| matches!(i.read.first.role, Role::Heading(_)))
                .and_then(|i| i.read.text)
                .map(|t| words(&t.value))
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    // The title that the chapter prints, before its name in
                    // the project.
                    let front = crate::markup::front::read(0, &chapter.source.text(), &mut vec![]);
                    let own = front.metadata["title"].as_str().map(words);
                    // A file without a title has a number in English, which
                    // is no name in a book of another language.
                    let made = |s: &str| !meta.language.starts_with("en") && *s == *format!("Chapter {}", c + 1);
                    let name = || Some(words(&chapter.title)).filter(|s| !s.is_empty() && !made(s));
                    own.filter(|s| !s.is_empty()).or_else(name)
                })
                .unwrap_or_else(|| words(&meta.title));
            titles.push(name);
            chapters.push(start..end);
            start = end;
        }
        let mut pages = vec![0; first.len()];
        let mut next = None;
        for (page, (f, foot)) in first.into_iter().zip(feet).enumerate().rev() {
            if let Some((mut index, mut offset)) = f.or(foot) {
                // In reading order a callout's title names the group.
                // Attach a page milestone to its first child on this
                // sheet. An empty group still owns its own milestone.
                while items[index].read.first.callout.is_some() {
                    let Some(child) = items.get(index + 1) else { break };
                    if child.read.parent != Some(items[index].read.id) || child.read.location.page != page {
                        break;
                    }
                    index += 1;
                    offset = 0;
                }
                // The marks follow one another as the pages do: a plate can
                // stand in the text after the words of the next page.
                next = Some(next.map_or((index, offset), |later: (usize, usize)| later.min((index, offset))));
            }
            if let Some((n, at)) = next.or_else(|| (!items.is_empty()).then(|| (items.len() - 1, 0))) {
                let item = &mut items[n];
                item.breaks.push((at, page));
                pages[page] = item.read.id.chapter;
            }
        }
        for item in &mut items {
            item.breaks.sort_unstable()
        }
        for i in 0..items.len() {
            let read = items[i].read;
            if let Some(t) = read.text {
                for (span, s) in t.spans.iter().enumerate() {
                    if let Inline::Footnote(key) = &s.role
                        && let Some(&target) = notes.get(&(read.id.chapter, key.as_ref()))
                    {
                        items[target].backlinks.push(Back { item: i, span })
                    }
                }
            }
        }
        let passages = crate::vdt::passages::passages(view);
        Ok(Self {
            view,
            passages,
            items,
            chapters,
            pages,
            titles,
            meta,
            blocks,
            objects,
            notes,
            pictures,
            calls,
            generated,
            listings: Default::default(),
        })
    }
    pub fn call_page(&self, item: usize, span: usize) -> usize {
        self.calls.get(&(item, span)).copied().unwrap_or_else(|| self.first_page(item))
    }
    pub fn locate(&self, f: &Fragment, location: Location) -> Option<usize> {
        if let Some(g) = &f.generated {
            self.generated.get(&(f.block, f.list(), g.ordinal)).copied()
        } else if f.object.is_some() {
            self.pictures.get(&location).copied()
        } else {
            self.blocks.get(&f.block).copied()
        }
    }
    pub fn contents_target(&self, i: usize) -> Option<usize> {
        let row = self.items[i].read.first;
        // The heading of a chapter in a list of figures names no place.
        let own = || self.view.locations(row.contents_entry()?.target).first().copied();
        let loc = self.view.contents_destination(row).or_else(own)?;
        self.locate(self.view.fragment(loc)?, loc).filter(|&t| t != i)
    }
    /// Bold and italic of the labels of references.
    pub fn references(&self) -> (bool, bool) {
        self.view.styles().body.references
    }
    pub fn target(&self, key: &str) -> Option<usize> {
        // An entry of a glossary shares its block with the whole list.
        if let Some(&n) = self.objects.get(key.trim_start_matches('#'))
            && self.items[n].read.first.list() != 0
        {
            return Some(n);
        }
        if let Some(at) = self.view.reference_location(key) {
            return self.locate(self.view.fragment(at)?, at);
        }
        // Generated objects can have private anchors outside the outline.
        self.objects.get(key.trim_start_matches('#')).copied().or_else(|| self.explanation(key))
    }
    pub fn note(&self, chapter: usize, key: &str) -> Option<usize> {
        self.notes.get(&(chapter, key)).copied()
    }
    /// Resolve the single logical heading whose visible contents belong
    /// to the opener's design. All publication modes use the same test.
    pub fn section_page(&self, item: usize) -> Option<&'a crate::Page> {
        let read = self.items.get(item)?.read;
        if !read.first.hidden {
            return None;
        }
        let page = self.view.page(read.location.page)?;
        (page.section.as_ref()?.block == read.id && page.section_content().next().is_some()).then_some(page)
    }
    pub fn first_page(&self, item: usize) -> usize {
        self.items[item].read.location.page
    }
    /// A generated figure number is never a substitute for an accessible description.
    pub fn alternative<'b>(&'b self, img: &'b crate::vdt::Image) -> &'b str {
        img.alternative(self.view.document())
    }
    pub fn validate_size(&self, bytes: usize, options: &ExportOptions) -> Result<()> {
        if bytes > options.max_bytes { Err(Error::Limit("publication bytes")) } else { Ok(()) }
    }
}
/// Restrict active links to external communications and navigation.
pub(crate) fn external(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once(':') else { return false };
    if rest.is_empty() || s.bytes().any(|b| b.is_ascii_control() || b == b'\\') {
        return false;
    }
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.starts_with("//") && rest.len() > 2,
        "mailto" | "tel" => true,
        _ => false,
    }
}
