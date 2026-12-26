//! Where the marks of the text landed: anchors and entries of the index.
use super::{Record, ink, rect};
use crate::{
    BlockId, BlockKind, Rect, Snapshot,
    layout::{part_hidden, part_palette},
    markup::Annotation,
    vdt::{Decoration, DecorationSource, GeneratedKind, Page, ReferenceKind},
};
use serde_json::{Value, json};

/// The page and the box of the line that sets a character of a block.
fn place(book: &Snapshot, id: BlockId, at: usize) -> Option<(usize, Rect)> {
    let mut last = None;
    for location in book.locations(id) {
        let page = book.page(location.page)?;
        let axes = page.flow_axes(&book.styles().page);
        let f = &page.fragments[location.fragment];
        for line in f.lines.iter() {
            let Some(span) = book.exchange_line_source(f, line) else { continue };
            if span.start.utf16 <= at || last.is_none() {
                last = Some((page.index, line.exchange_bounds(axes)));
            }
        }
        if last.is_none() {
            last = Some((page.index, axes.bounds(f.transform.bounds(f.bounds))));
        }
    }
    last
}

/// Where a destination stands in the list: its class, the block that shows
/// it, containers before the marks of the text, and its place in the source.
type Turn = (usize, BlockId, bool, i64);

/// A text that a container can open with.
fn opens(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Quote | BlockKind::ListItem(..))
}

/// The first words of a container: a link to it leads there.
fn host(book: &Snapshot, id: BlockId) -> Option<BlockId> {
    let chapter = book.chapter(id.chapter)?;
    let after = (id.index + 1..chapter.len()).find(|&i| chapter.block(i).is_some_and(|b| opens(&b.kind)))?;
    Some(BlockId { chapter: id.chapter, index: after })
}

/// Where the source of a formula names it.
fn labelled(book: &Snapshot, id: BlockId, key: &str) -> Option<usize> {
    let span = book.source(id)?;
    let source = &book.document().chapter(id.chapter)?.source;
    let text = source.slice(span.start.utf8..span.end.utf8).ok()?;
    let at = text.match_indices("\\label{").find(|(i, m)| {
        let rest = &text[i + m.len()..];
        rest.split('}').next().is_some_and(|name| name.trim() == key)
    })?;
    Some(span.start.utf16 + text[..at.0].encode_utf16().count())
}

/// The destinations with a name: the titles, the pages, the entries of the
/// bibliography and of the glossary, and the marks of the text.
pub(super) fn anchors(book: &Snapshot) -> Vec<Value> {
    const TITLE: usize = 0;
    const PAGE: usize = 1;
    const ENTRY: usize = 2;
    const TERM: usize = 3;
    const MARK: usize = 4;
    const CONTENTS: usize = 5;
    let mut out: Vec<(Turn, Value)> = vec![];
    for (key, target) in book.reference_targets() {
        let id = target.block;
        let (ReferenceKind::Heading(_) | ReferenceKind::Anchor, Some(block)) = (&target.kind, book.block(id)) else {
            continue;
        };
        if key.starts_with("index-mark-") || block.figure.is_some() || matches!(block.kind, BlockKind::Score(..)) {
            continue;
        }
        let titled = matches!(target.kind, ReferenceKind::Heading(_));
        // A title is a destination there by the name its author gave it only.
        if titled && block.attrs.get("id").is_none_or(|id| id.as_str() != key) {
            continue;
        }
        let base = book.source(id).map_or(0, |s| s.start.utf16) as i64;
        let mut mark = |turn: (BlockId, bool, i64), (page, r): (usize, Rect), at: i64| {
            let anchor = json!({"id":key,"kind":"anchor","pageIndex":page,"x":r.x,"y":r.y,"sourceStart":at});
            out.push(((MARK, turn.0, turn.1, turn.2), anchor));
        };
        let of = |m: &&Annotation| m.name.as_ref() == "anchor" && m.attrs.get("id").is_some_and(|v| v == key);
        if let Some(note) = block.annotations.iter().find(of) {
            let Some(place) = place(book, id, (base + note.anchor) as usize) else { continue };
            let at = base + note.range.start;
            mark((id, true, at), place, at);
            continue;
        }
        // A numbered statement is known by its first words.
        let container = |i: &usize| {
            let block = book.chapter(id.chapter)?.block(*i)?;
            (matches!(block.kind, BlockKind::Begin(_)) && block.attrs.get("id")?.as_str() == key).then_some(())
        };
        let opened = (0..=id.index).rev().take(4).find(|i| container(i).is_some());
        if let Some(index) = opened {
            let id = BlockId { chapter: id.chapter, index };
            let base = book.source(id).map_or(0, |s| s.start.utf16) as i64;
            let place = host(book, id).and_then(|h| Some((h, place(book, h, book.source(h)?.start.utf16)?)));
            if let Some((host, place)) = place {
                // The innermost one that opens with these words is first.
                mark((host, false, -base), place, base);
                continue;
            }
        }
        let Some(page) = book.reference_location(key).and_then(|l| book.page(l.page).map(|p| (p, l.fragment))) else {
            continue;
        };
        let (page, f) = (page.0, &page.0.fragments[page.1]);
        let axes = page.flow_axes(&book.styles().page);
        let first = f.lines.first().filter(|l| l.line.listing.is_some());
        let bounds = first.map_or(axes.bounds(f.transform.bounds(f.bounds)), |l| l.exchange_bounds(axes));
        let entry = matches!(f.generated.as_ref().map(|g| &g.kind), Some(GeneratedKind::BibliographyEntry(_)));
        let class = if titled {
            TITLE
        } else if entry {
            ENTRY
        } else if key.starts_with("gls-") {
            TERM
        } else {
            let at = labelled(book, id, key).map_or(base, |at| at as i64);
            mark((id, true, at), (page.index, bounds), at);
            continue;
        };
        let kind = if titled { "heading" } else { "anchor" };
        let anchor = json!({"id":key,"kind":kind,"pageIndex":page.index,"x":bounds.x,"y":bounds.y});
        // Entries made by one directive follow the pages.
        let at = if titled { base } else { page.index as i64 * 1_000_000 + bounds.y as i64 };
        out.push(((class, id, false, at), anchor));
    }
    let nowhere = BlockId { chapter: 0, index: 0 };
    let mut named = std::collections::BTreeSet::new();
    for page in book.pages() {
        // A name that is written twice leads to the first page.
        if let Some(id) = page.stable_id().filter(|id| named.insert(*id)) {
            let anchor = json!({"id":id,"kind":"anchor","pageIndex":page.index,"x":0,"y":0});
            out.push(((PAGE, nowhere, false, page.index as i64), anchor));
        }
    }
    // A list of contents is a destination without a name in the text.
    let first = |p: &&Page| p.fragments.iter().any(|f| f.contents_entry().is_some());
    if book.reference_target("toc").is_none()
        && let Some(page) = book.pages().find(first)
        && let Some(f) = page.fragments.iter().find(|f| f.contents_entry().is_some())
    {
        let r = page.flow_axes(&book.styles().page).bounds(f.bounds);
        let anchor = json!({"id":"toc","kind":"anchor","pageIndex":page.index,"x":r.x,"y":r.y});
        out.push(((CONTENTS, nowhere, false, 0), anchor));
    }
    out.sort_by_key(|(turn, _)| *turn);
    out.into_iter().map(|(_, v)| v).collect()
}

/// The parts that take effect without a page of their own.
pub(super) fn parts(book: &Snapshot, names: &super::block::Names) -> Vec<Value> {
    let mut out = vec![];
    for chapter in 0.. {
        let Some(text) = book.chapter(chapter) else { break };
        let mut open = vec![];
        for (index, block) in text.blocks().enumerate() {
            match &block.kind {
                BlockKind::Begin(name) if name.as_ref() == "part" => open.push(block),
                BlockKind::End(name) if name.as_ref() == "part" => {
                    let Some(part) = open.pop().filter(|b| open.is_empty() && part_hidden(book.styles(), b)) else {
                        continue;
                    };
                    let attr = |key: &str| part.attrs.get(key).map_or("", |v| v.trim());
                    let mut mark = Record::default();
                    mark.set("afterContentIndex", names.index(BlockId { chapter, index }));
                    mark.set("number", attr("number")).set("title", attr("title"));
                    mark.some("palette", palette(&part_palette(attr("palette"))));
                    out.push(mark.into());
                }
                _ => (),
            }
        }
    }
    out
}

/// The colours that a part changes, if it changes any.
pub(super) fn palette(colors: &std::collections::BTreeMap<std::sync::Arc<str>, std::sync::Arc<str>>) -> Option<Value> {
    let named = colors.iter().map(|(k, v)| (k.to_string(), Value::from(v.as_ref())));
    (!colors.is_empty()).then(|| Value::Object(named.collect()))
}

/// The marks of the index and their pages.
pub(super) fn index(book: &Snapshot) -> Vec<Value> {
    let mut out = vec![];
    for chapter in 0.. {
        let Some(text) = book.chapter(chapter) else { break };
        for (index, block) in text.blocks().enumerate() {
            let id = BlockId { chapter, index };
            let Some(base) = book.source(id).map(|s| s.start.utf16 as i64) else { continue };
            for mark in block.annotations.iter().filter(|m| m.name.as_ref() == "index") {
                if let Some((page, _)) = place(book, id, (base + mark.anchor) as usize) {
                    out.push(json!({"sourceStart":base + mark.range.start,"pageIndex":page}));
                }
            }
        }
    }
    out
}

/// The numbers of the lines in the margin of a page.
pub(super) fn line_numbers(sheet: super::Sheet<'_>) -> Option<Value> {
    let page = sheet.page;
    let numbers = page.decorations.iter().zip(page.decoration_sources.iter());
    // The numbers of a mirrored page have their places on the sheet.
    let axes = if sheet.axes.0[0] < 0. { Default::default() } else { sheet.axes };
    let mut whole: Option<Rect> = None;
    let mut blocks = vec![];
    for (d, _) in numbers.filter(|(_, s)| **s == DecorationSource::LineNumber) {
        let Decoration::Text(line) = d else { continue };
        let bounds = axes.bounds(line.bounds);
        whole = Some(whole.map_or(bounds, |w| w.union(bounds)));
        let mut out = Record::default();
        super::slot::text(&mut out, sheet, line.bounds, &[line], false, axes);
        out.0.remove("direction");
        out.0["lines"][0]["xOffset"] = 0.into();
        blocks.push(Value::from(std::mem::take(out.set("artifact", true))));
    }
    whole.map(|w| json!({"bbox":rect(w),"blocks":blocks}))
}

/// The holes of the leaf and its outline.
pub(super) fn die(page: &Page) -> Option<Value> {
    let cut = page.die_cut.as_deref()?;
    let mut out = Record::default();
    let holes: Vec<_> = cut.holes.iter().map(|h| ink::contours(&h.path).concat()).collect();
    let sources: Vec<&str> = cut.holes.iter().map(|h| h.die.as_ref()).collect();
    out.set("holes", holes).set("sources", sources);
    out.set("wrapGapPx", cut.holes.iter().map(|h| h.clearance).collect::<Vec<_>>());
    out.some("outline", cut.outline.as_deref().map(ink::contours));
    Some(out.into())
}
