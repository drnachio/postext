//! Where the marks of the text landed: anchors and entries of the index.
use super::{Record, hex, ink, rect};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, BlockKind, Rect, Snapshot,
    layout::{part_hidden, part_palette},
    markup::{Annotation, ListKind},
    vdt::{Decoration, DecorationSource, GeneratedKind, LineRole, Page, ReferenceKind, Role},
};
use std::collections::BTreeSet;

fn visible(book: &Snapshot, id: BlockId, at: usize) -> bool {
    book.locations(id).iter().filter_map(|l| book.page(l.page)?.fragments.get(l.fragment)).any(|f| {
        f.lines
            .iter()
            .filter_map(|line| book.exchange_line_source(f, line))
            .any(|span| (span.start.utf16..span.end.utf16).contains(&at))
    })
}

/// A mark in a chapter host can be between the last laid line of
/// a transferred story and the first line of the next story. Until
/// the receiving chapter supplies the final place use the neighbouring
/// line, as for a zero-width mark between two paragraphs.
fn adjacent(book: &Snapshot, chapter: usize, at: usize, after: bool) -> Option<usize> {
    let mut previous = None;
    let mut next = None;
    for page in book.pages() {
        for f in page.fragments.iter().filter(|f| f.block.chapter == chapter) {
            for span in f.lines.iter().filter_map(|line| book.exchange_line_source(f, line)) {
                let key = (span.start.utf16, page.index);
                if key.0 <= at && previous.is_none_or(|old| key > old) {
                    previous = Some(key)
                }
                if key.0 > at && next.is_none_or(|old| key < old) {
                    next = Some(key)
                }
            }
        }
    }
    (if after { next.or(previous) } else { previous.or(next) }).map(|(_, page)| page)
}

/// The page and the box of the line that sets a character of a block.
pub(super) fn place(book: &Snapshot, id: BlockId, at: usize) -> Option<(usize, Rect)> {
    let mut last = None;
    for location in book.locations(id) {
        let page = book.page(location.page)?;
        let axes = page.flow_axes(&book.styles().page);
        let f = &page.fragments[location.fragment];
        // A figure that the block calls has no words of it.
        if matches!(f.role, Role::Figure | Role::Table | Role::Diagram) {
            continue;
        }
        // The numbers beside a listing are at no place of their own.
        for line in f.lines.iter().filter(|l| f.role != Role::Code || l.role == LineRole::Body) {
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

/// Where an exercise is found. All that it prints, its answer too, is said to
/// come from its fence: a first line of several that goes on into its words is
/// the place, or else the last line of all.
fn answered(book: &Snapshot, id: BlockId) -> Option<(usize, Rect)> {
    let BlockKind::Begin(name) = &book.block(id)?.kind else { return None };
    if name.as_ref() != "exercise" {
        return None;
    }
    let end = super::block::closing(book, id)?;
    let mut found: Option<(usize, Rect)> = None;
    let mut last = None;
    for page in book.pages() {
        let axes = page.flow_axes(&book.styles().page);
        for f in page.fragments.iter() {
            let own = match f.generated.as_ref().map(|g| &g.kind) {
                Some(GeneratedKind::Exercise(owner)) => owner == &id,
                Some(_) => false,
                None => f.block > id && f.block < end && f.callout.is_none(),
            };
            let line = f.lines.iter().find(|l| l.role.is_text() || l.role == LineRole::Generated);
            let Some(line) = line.filter(|_| own && !f.hidden && f.first_line == 0) else { continue };
            let place = (page.index, line.exchange_bounds(axes));
            if (f.lines.len() > 1 || !f.last) && found.is_none_or(|(at, _)| at == page.index) {
                found = Some(place);
            }
            last = Some(place);
        }
    }
    found.or(last)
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
    Some(span.start.utf16 + text[..at.0].utf16_len())
}

/// The numbers of the callouts of a listing, each with its row.
fn callouts(block: &Block) -> Vec<(usize, u64)> {
    let model = block.model.as_deref().filter(|_| matches!(block.kind, BlockKind::Code(_)));
    let rows = model.and_then(|m| m["callouts"].as_array()).into_iter().flatten();
    let numbers = |row: &serde_json::Value| -> Vec<_> {
        let at = row["line"].as_u64().unwrap_or_default() as usize;
        row["numbers"].as_array().into_iter().flatten().filter_map(|n| Some((at, n.as_u64()?))).collect()
    };
    rows.flat_map(numbers).collect()
}

/// A listing with callouts, its numbered rows and the items after it that
/// explain them, with their places in the source.
fn listing(book: &Snapshot, id: BlockId) -> Vec<(BlockId, String, usize)> {
    let Some(block) = book.block(id) else { return vec![] };
    let numbers = callouts(block);
    let name = block.attrs.get("id").map(|n| n.trim()).filter(|n| !n.is_empty() && !numbers.is_empty());
    let Some(name) = name else { return vec![] };
    let start = |id| book.source(id).map_or(0, |s| s.start.utf16);
    let row = |n: usize| {
        let unit = block.text.value.split_inclusive('\n').take(n).map(|l| l.utf16_len()).sum();
        start(id) + block.text.original(unit).unwrap_or_default()
    };
    let mut out = vec![(id, name.to_owned(), row(0))];
    let mut read = BTreeSet::new();
    let first = numbers.into_iter().filter(|(_, n)| read.insert(*n));
    out.extend(first.map(|(line, n)| (id, format!("{name}-{n}"), row(line))));
    let mut read = BTreeSet::new();
    for index in id.index + 1.. {
        let item = BlockId { index, ..id };
        let Some(b) = book.block(item) else { break };
        match b.kind {
            BlockKind::ListItem(_, depth, _) if depth > 1 && !read.is_empty() => (),
            BlockKind::ListItem(ListKind::Ordered, 1, number) => {
                let n = number.map_or(read.len() as u64 + 1, u64::from);
                read.insert(n);
                out.push((item, format!("{name}-{n}-item"), start(item) + b.text.original(0).unwrap_or_default()));
            }
            _ => break,
        }
    }
    out
}

/// The destinations with a name: the titles, the pages, the entries of the
/// bibliography and of the glossary, and the marks of the text.
pub(super) fn anchors(book: &Snapshot, transferred: &BTreeSet<BlockId>, carried: &[Value]) -> Vec<Value> {
    const TITLE: usize = 0;
    const PAGE: usize = 1;
    const ENTRY: usize = 2;
    const TERM: usize = 3;
    const MARK: usize = 4;
    const CONTENTS: usize = 5;
    let mut out: Vec<(Turn, Value)> = vec![];
    let pages: std::collections::BTreeSet<&str> = book.pages().filter_map(|p| p.stable_id()).collect();
    for (key, target) in book.reference_targets() {
        let id = target.block;
        if super::carried::from(book, id.chapter).is_some() {
            continue;
        }
        let (ReferenceKind::Heading(_) | ReferenceKind::Anchor, Some(block)) = (&target.kind, book.block(id)) else {
            continue;
        };
        // The list of works can stand after the words of a figure.
        let figure = block.figure.is_some() && !key.starts_with("ref-");
        if key.starts_with("index-mark-") || figure || matches!(block.kind, BlockKind::Score(..)) {
            continue;
        }
        // Its rows are destinations of their own.
        if !callouts(block).is_empty() {
            continue;
        }
        let titled = matches!(target.kind, ReferenceKind::Heading(_));
        // A title is a destination there by the name its author gave it only.
        if titled && block.attrs.get("id").is_none_or(|id| id.as_str() != key) {
            continue;
        }
        // A page with a template is a destination of its own, given below.
        let page = |i: &usize| {
            let block = book.chapter(id.chapter).and_then(|c| c.block(*i));
            block.is_some_and(|b| {
                matches!(&b.kind, BlockKind::Begin(name) if &**name == "composedPage")
                    && b.attrs.get("id").is_some_and(|id| id == key)
            })
        };
        if pages.contains(key) && (0..=id.index).rev().any(|i| page(&i)) {
            continue;
        }
        let base = book.source(id).map_or(0, |s| s.start.utf16) as i64;
        let body = book.chapter(id.chapter).map_or(0, |c| c.front.body.utf16) as i64;
        let mut mark = |turn: (BlockId, bool, i64), (page, r): (usize, Rect), at: i64| {
            let anchor = json!({"id":key,"kind":"anchor","pageIndex":page,"x":r.x,"y":r.y,"sourceStart":at - body});
            out.push(((MARK, turn.0, turn.1, turn.2), anchor));
        };
        let of = |m: &&Annotation| m.name.as_ref() == "anchor" && m.attrs.get("id").is_some_and(|v| v == key);
        if let Some(note) = block.annotations.iter().find(of) {
            let anchor = (base + note.anchor) as usize;
            if transferred.contains(&id) && !visible(book, id, anchor) {
                continue;
            }
            let Some(place) = place(book, id, anchor) else { continue };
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
            let first = host(book, id).and_then(|h| Some((h, place(book, h, book.source(h)?.start.utf16)?)));
            let place = first.map(|(h, place)| (h, answered(book, id).unwrap_or(place)));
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
        // Entries made by one directive follow the order of their list.
        let listed = f.generated.as_ref().filter(|g| entry || matches!(g.kind, GeneratedKind::Glossary(_)));
        let row = listed.map_or(page.index as i64 * 1_000_000 + bounds.y as i64, |g| g.ordinal as i64);
        let at = if titled { base } else { row };
        out.push(((class, id, false, at), anchor));
    }
    for chapter in 0.. {
        let Some(text) = book.chapter(chapter) else { break };
        let body = text.front.body.utf16;
        for (host, name, at) in (0..text.len()).flat_map(|index| listing(book, BlockId { chapter, index })) {
            let Some((page, r)) = place(book, host, at) else { continue };
            let anchor = json!({"id":name,"kind":"anchor","pageIndex":page,"x":r.x,"y":r.y,"sourceStart":at - body});
            out.push(((MARK, host, true, at as i64), anchor));
        }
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
    for mark in carried {
        let Some(mut item) = mark.get("anchor").cloned() else { continue };
        let heading = mark["kind"] == "heading";
        let class = if heading { TITLE } else { MARK };
        item["kind"] = mark["kind"].clone();
        item["pageIndex"] = mark["pageIndex"].clone();
        // Only a named inline anchor has a source field on the
        // destination. A heading has it on its outline entry.
        if !heading {
            item["chapter"] = mark["chapter"].clone();
            item["sourceStart"] = mark["sourceStart"].clone();
        }
        let at = mark["sourceStart"].as_u64().unwrap_or_default() as i64;
        out.push(((class, BlockId { chapter: usize::MAX, index: 0 }, true, at), item));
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
                    let id = BlockId { chapter, index };
                    mark.set("afterContentIndex", names.index(id) + book.interchange_place(id) - index);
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
pub(super) fn index(book: &Snapshot, transferred: &BTreeSet<BlockId>) -> Vec<Value> {
    let mut out = vec![];
    for chapter in 0.. {
        let Some(text) = book.chapter(chapter) else { break };
        if super::carried::from(book, chapter).is_some() {
            continue;
        }
        // The places of the marks are in the text after the front matter.
        let body = text.front.body.utf16 as i64;
        for (index, block) in text.blocks().enumerate() {
            let id = BlockId { chapter, index };
            let Some(base) = book.source(id).map(|s| s.start.utf16 as i64) else { continue };
            let marks = block.annotations.iter().filter(|m| m.name.as_ref() == "index");
            for (number, mark) in marks.enumerate() {
                let key = crate::layout::book_index::target(id, number);
                // Only a book that prints an index knows their places.
                let known = book.reference_location(&key).map(|at| at.page);
                let at = (base + mark.anchor) as usize;
                // Unset text is provisionally attached to the nearest
                // line. The receiver supplies the final page at merge.
                let next = if transferred.contains(&id) && !visible(book, id, at) {
                    adjacent(book, id.chapter, at, mark.anchor >= mark.range.start)
                } else {
                    None
                };
                let page = next.or(known).or_else(|| Some(place(book, id, at)?.0));
                if let Some(page) = page {
                    out.push(json!({"sourceStart":base + mark.range.start - body,"pageIndex":page}));
                }
            }
        }
    }
    out
}

/// Attach each number to a row of the interchanged block. Markers and
/// titles live outside its `lines`. Numbers arrive in reading order, so
/// advance once through a long fragment even when every row is numbered.
pub(super) fn line_number_marks(sheet: super::Sheet<'_>) -> Vec<Value> {
    let page = sheet.page;
    let (mut fragment, mut from, mut row) = (usize::MAX, 0, 0);
    page.line_number_marks
        .iter()
        .map(|mark| {
            if fragment != mark.fragment || from > mark.line {
                (fragment, from, row) = (mark.fragment, 0, 0);
            }
            let lines = &page.fragments[fragment].lines;
            row += lines[from..mark.line]
                .iter()
                .filter(|l| matches!(l.role, crate::vdt::LineRole::Body | crate::vdt::LineRole::Generated))
                .count();
            from = mark.line;
            json!({
                "number": mark.number,
                "label": mark.label.as_ref(),
                "columnIndex": page.columns[mark.column].index,
                "blockId": super::block::Names::fragment(sheet, fragment),
                "lineIndex": row
            })
        })
        .collect()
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
        out.0.shift_remove("direction");
        if let Some(first) = out.0.get_mut("lines").and_then(|l| l.as_array_mut()?.first_mut()) {
            first["xOffset"] = 0.into();
        }
        blocks.push(Value::from(std::mem::take(out.set("artifact", true))));
    }
    let flat = !sheet.book.styles().page.writing.vertical();
    let listings = page.fragments.iter().enumerate().filter(|(_, f)| flat && f.role == Role::Code);
    let frames = page.composed.iter().flat_map(|c| c.frames.iter()).collect::<Vec<_>>();
    for (line, scale) in listings.flat_map(|(at, f)| {
        // They are on the page and not in the frame. Its size reaches them,
        // but 1.x does not turn them with it.
        let frame = frames.iter().find(|b| b.fragments.contains(&at));
        let scale = frame
            .map_or((Default::default(), 1.), |b| (crate::Transform::scale_about(b.rect.origin(), b.scale), b.scale));
        f.lines.iter().map(move |line| (line, scale))
    }) {
        let Some(row) = line.line.listing.as_ref().filter(|r| r.number.is_some()) else { continue };
        let Some((label, run)) = row.label.as_ref().and_then(|l| Some((l, l.runs.first()?))) else { continue };
        let own = axes.bounds(line.bounds);
        let baseline = own.y + line.exchange_baseline(sheet.book.fonts());
        let left = own.x - line.line.offset + label.offset;
        let (to, scale) = scale;
        let bounds = to.bounds(Rect::new(left, baseline - run.size * 0.8, label.natural, run.size));
        let baseline = to.apply(crate::Point::new(0., baseline)).y;
        let mut size = run.clone();
        size.size *= scale;
        whole = Some(whole.map_or(bounds, |w| w.union(bounds)));
        blocks.push(json!({
            "kind":"text","bbox":rect(bounds),"fontString":super::block::face(sheet.book, &size),"color":hex(run.color),
            "lines":[{"text":label.text.trim(),"xOffset":0,"baselineY":baseline,"width":bounds.width}],
            "clip":false,"artifact":true,
        }));
    }
    whole.map(|w| json!({"bbox":rect(w),"blocks":blocks}))
}

/// The dies that raise or press the paper.
pub(super) fn plates(page: &Page) -> Option<Vec<Value>> {
    let one = |p: &crate::ReliefPlate| {
        let process = match p.relief {
            crate::Relief::Emboss => "emboss",
            crate::Relief::Deboss => "deboss",
        };
        json!({"process":process,"paths":ink::contours(&p.path),"source":p.source.as_ref()})
    };
    (!page.plates.is_empty()).then(|| page.plates.iter().map(one).collect())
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
