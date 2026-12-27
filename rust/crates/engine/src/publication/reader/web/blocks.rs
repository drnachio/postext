//! The names of the blocks, as 1.x counts them in each chapter.
use super::super::Book;
use crate::{
    BlockId, BlockKind,
    vdt::{Fragment, Location, Object, Role},
};
use std::collections::BTreeMap;

/// A part of a box, or of the frame of a listing, and how many things it has.
struct Piece {
    at: Location,
    name: String,
    inside: usize,
}

/// The name of a paragraph in a part of its box, and its parts so far there.
#[derive(Default)]
struct Text {
    base: String,
    held: Option<usize>,
    parts: usize,
}

/// The things of a chapter in the order of 1.x: the notes at its end go last.
fn order(book: &Book<'_>, items: std::ops::Range<usize>, places: &[Vec<Location>]) -> Vec<usize> {
    let mut order: Vec<_> = items.collect();
    order.sort_by_cached_key(|&i| {
        let read = &book.items[i].read;
        let last = matches!(read.first.role, Role::Note(_)).then(|| places[i].first().copied());
        (last, read.id.index, i)
    });
    order
}

/// Names each part of a block by its place. A cut paragraph keeps its number. A box, a listing or a table takes a new one after each
/// cut, and what is inside counts from the start of its part. What is in a
/// box inside another counts with the outer one.
pub(super) fn names(book: &Book<'_>) -> BTreeMap<Location, String> {
    let view = book.view;
    let gathered = view.styles().settings["footnotes"]["placement"] == "chapterEnd";
    let mut places = vec![vec![]; book.items.len()];
    for (page, p) in view.pages().enumerate() {
        for (fragment, f) in p.fragments.iter().enumerate() {
            let at = Location { page, fragment };
            if let Some(i) = book.locate(f, at) {
                places[i].push(at);
            }
        }
    }
    let mut names = BTreeMap::new();
    let mut boxes: BTreeMap<BlockId, Vec<Piece>> = BTreeMap::new();
    let mut outer: BTreeMap<BlockId, BlockId> = BTreeMap::new();
    let mut parts = 0;
    for items in &book.chapters {
        let mut count = 0;
        let mut next = || {
            count += 1;
            format!("block-{}", count - 1)
        };
        for i in order(book, items.clone(), &places) {
            let read = &book.items[i].read;
            let own = std::mem::take(&mut places[i]);
            let mut add = |at: Location, name: String| _ = names.insert(at, name);
            if let Role::Note(key) = &read.first.role
                && !gathered
            {
                for at in own {
                    let from = view.fragment(at).map_or(0, |f| f.first_line);
                    add(at, if from == 0 { format!("fn-{key}") } else { format!("fnc-{from}-{key}") });
                }
                continue;
            }
            if matches!(&read.block.kind, BlockKind::Begin(name) if &**name == "part") {
                for (n, at) in own.into_iter().enumerate() {
                    add(at, if n == 0 { format!("part-{parts}") } else { format!("part-{parts}-cont-{n}") });
                }
                parts += 1;
                continue;
            }
            if let Some(key) = read.first.anchor.as_deref()
                && read.first.object.is_some()
                && read.first.floating
            {
                next();
                for at in own {
                    let start = view.fragment(at).map_or(0, row);
                    add(at, if start == 0 { format!("float-{key}") } else { format!("float-{key}-cont-{start}") });
                }
                continue;
            }
            let root = read.parent.map(|id| outer.get(&id).copied().unwrap_or(id));
            let mut text = Text::default();
            // The frame of a listing holds its text.
            let mut frame: Vec<Piece> = vec![];
            for at in own {
                let Some(f) = view.fragment(at) else { continue };
                let framed = f.callout.is_some();
                let pieces = root.and_then(|id| boxes.get_mut(&id)).filter(|all| !all.is_empty());
                let held = pieces.as_ref().map(|all| all.partition_point(|p| p.at <= at).saturating_sub(1));
                let number = || {
                    let Some((pieces, held)) = pieces.zip(held) else { return next() };
                    let piece = &mut pieces[held];
                    piece.inside += 1;
                    format!("{}-c{}", piece.name, piece.inside - 1)
                };
                let name = if framed {
                    let name = number();
                    frame.push(Piece { at, name: name.clone(), inside: 0 });
                    name
                } else if let Some(piece) = frame.last_mut().filter(|_| root.is_none()) {
                    piece.inside += 1;
                    format!("{}-c{}", piece.name, piece.inside - 1)
                } else if f.object.is_some() || !frame.is_empty() || text.parts == 0 || text.held != held {
                    text = Text { base: number(), held, parts: 1 };
                    text.base.clone()
                } else {
                    text.parts += 1;
                    format!("{}-cont-{}", text.base, text.parts - 1)
                };
                add(at, name);
            }
            if read.first.callout.is_some() {
                match root {
                    Some(id) => _ = outer.insert(read.id, id),
                    None => _ = boxes.insert(read.id, frame),
                }
            }
        }
    }
    names
}

/// The first row of a part of a table.
fn row(f: &Fragment) -> usize {
    match f.object.as_deref() {
        Some(Object::Table(t)) => t.part.as_ref().map_or(0, |p| p.start),
        _ => 0,
    }
}
