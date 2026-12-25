//! Where the marks of the text landed: anchors and entries of the index.
use super::{Record, ink, rect};
use crate::{
    BlockId, BlockKind, Rect, Snapshot,
    layout::{part_hidden, part_palette},
    markup::Annotation,
    vdt::{Decoration, DecorationSource, Page, ReferenceKind},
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

/// The destinations with a name, in the order of the manuscript.
pub(super) fn anchors(book: &Snapshot) -> Vec<Value> {
    let mut out: Vec<(BlockId, i64, usize, f64, Value)> = vec![];
    for (key, target) in book.reference_targets() {
        let id = target.block;
        let (ReferenceKind::Heading(_) | ReferenceKind::Anchor, Some(block)) = (&target.kind, book.block(id)) else {
            continue;
        };
        if key.starts_with("index-mark-") || block.figure.is_some() || matches!(block.kind, BlockKind::Score(..)) {
            continue;
        }
        let titled = matches!(target.kind, ReferenceKind::Heading(_));
        // A title without a name of its own is no destination there.
        if titled && !block.attrs.contains_key("id") {
            continue;
        }
        let base = book.source(id).map_or(0, |s| s.start.utf16) as i64;
        let of = |m: &&Annotation| m.name.as_ref() == "anchor" && m.attrs.get("id").is_some_and(|v| v == key);
        if let Some(mark) = block.annotations.iter().find(of) {
            let Some((page, r)) = place(book, id, (base + mark.anchor) as usize) else { continue };
            let at = base + mark.range.start;
            let anchor = json!({"id":key,"kind":"anchor","pageIndex":page,"x":r.x,"y":r.y,"sourceStart":at});
            out.push((id, at, page, r.y, anchor));
            continue;
        }
        let Some(page) = book.reference_location(key).and_then(|l| book.page(l.page).map(|p| (p, l.fragment))) else {
            continue;
        };
        let (page, f) = (page.0, &page.0.fragments[page.1]);
        let axes = page.flow_axes(&book.styles().page);
        let first = f.lines.first().filter(|l| l.line.listing.is_some());
        let bounds = first.map_or(axes.bounds(f.transform.bounds(f.bounds)), |l| l.exchange_bounds(axes));
        let kind = if titled { "heading" } else { "anchor" };
        let anchor = json!({"id":key,"kind":kind,"pageIndex":page.index,"x":bounds.x,"y":bounds.y});
        out.push((id, base, page.index, bounds.y, anchor));
    }
    // The pages with a name stand after the text.
    let mut named = std::collections::BTreeSet::new();
    for page in book.pages() {
        // A name that is written twice leads to the first page.
        if let Some(id) = page.stable_id().filter(|id| named.insert(*id)) {
            let at = BlockId { chapter: usize::MAX, index: 1 };
            out.push((at, 0, page.index, 0., json!({"id":id,"kind":"anchor","pageIndex":page.index,"x":0,"y":0})));
        }
    }
    // A list of contents is a destination without a name in the text.
    let first = |p: &&Page| p.fragments.iter().any(|f| f.contents_entry().is_some());
    if book.reference_target("toc").is_none()
        && let Some(page) = book.pages().find(first)
        && let Some(f) = page.fragments.iter().find(|f| f.contents_entry().is_some())
    {
        let r = page.flow_axes(&book.styles().page).bounds(f.bounds);
        let id = BlockId { chapter: usize::MAX, index: 0 };
        out.push((id, 0, page.index, r.y, json!({"id":"toc","kind":"anchor","pageIndex":page.index,"x":r.x,"y":r.y})));
    }
    out.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)).then(a.3.total_cmp(&b.3)));
    out.into_iter().map(|(.., v)| v).collect()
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
