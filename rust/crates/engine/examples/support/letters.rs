//! Letters and words written all over a chapter. Every revision is compared
//! with the same text composed from nothing, outside the clock.
use postext_engine::{BlockId, BlockKind, Document, Edit, Engine, Reflow, Result, Snapshot};
use serde_json::{Value, json};
use std::time::Instant;

/// Where two descriptions part, with what each of them says there.
fn apart(a: &str, b: &str) -> String {
    let at = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let near = |s: &str| s.chars().skip(at.saturating_sub(90)).take(150).collect::<String>();
    format!("{} / {}", near(a), near(b))
}

fn same(a: &Snapshot, b: &Snapshot) -> Option<String> {
    if a.page_count() != b.page_count() {
        return Some(format!("{} pages for {}", a.page_count(), b.page_count()));
    }
    if let Some((p, _)) = a.pages().zip(b.pages()).find(|(p, q)| p != q) {
        let q = b.page(p.index).unwrap();
        let block = p.fragments.iter().zip(q.fragments.iter()).find(|(x, y)| x != y).map(|(x, _)| x.block.index);
        return Some(format!("page {} block {block:?}: {}", p.index, apart(&format!("{p:?}"), &format!("{q:?}"))));
    }
    for chapter in 0..a.document().chapter_count() {
        for index in 0..a.chapter(chapter)?.len() {
            let id = BlockId { chapter, index };
            if a.source(id) != b.source(id) || a.locations(id) != b.locations(id) {
                return Some(format!("chapter {chapter} block {index}"));
            }
        }
    }
    (a.diagnostics() != b.diagnostics()).then(|| "findings".into())
}

fn kind(kind: &BlockKind) -> Option<&'static str> {
    match kind {
        BlockKind::Paragraph => Some("paragraph"),
        BlockKind::ListItem(..) => Some("item"),
        BlockKind::Heading(_) => Some("heading"),
        _ => None,
    }
}

/// `count` places, spread over the text blocks of the chapters.
pub(super) fn probe(engine: &Engine, doc: Document, count: usize) -> Result<Value> {
    let mut session = engine.session(doc)?;
    let mut view = session.compose()?;
    let pages = view.page_count();
    let mut out = vec![];
    let clean = same(&view, &engine.compose(view.document())?);
    if let Some(why) = clean {
        return Ok(json!({"pages":pages,"unstable":why}));
    }
    for i in 0..count {
        let at = i % view.document().chapter_count();
        let chapter = view.chapter(at).unwrap();
        let blocks: Vec<_> = (0..chapter.len())
            .filter_map(|index| Some((index, kind(&chapter.block(index)?.kind)?)))
            .filter(|&(index, _)| !view.locations(BlockId { chapter: at, index }).is_empty())
            .collect();
        if blocks.is_empty() {
            continue;
        }
        let (index, kind) = blocks[(i * 7919 + blocks.len() / 2) % blocks.len()];
        let range = view.source(BlockId { chapter: at, index }).unwrap().bytes();
        let raw = view.document().chapter(at).unwrap().source.slice(range.clone())?.into_owned();
        let letter = |c: char| c.is_alphabetic() && !c.is_ascii_uppercase();
        let inside: Vec<_> = raw
            .char_indices()
            .zip(raw.chars().skip(1))
            .filter(|&((_, a), b)| letter(a) && letter(b))
            .map(|((at, a), _)| at + a.len_utf8())
            .collect();
        let Some(&offset) = inside.get(inside.len() * (1 + i % 5) / 6) else { continue };
        // Besides letters and words: a new paragraph, enough text for more
        // sheets, and a block taken away.
        let (what, text) = match i % 8 {
            3 | 7 => ("words", "a few more words in ".repeat(3)),
            4 => ("parting", "\n\n".to_owned()),
            5 => ("sheet", " and some more words".repeat(260)),
            6 => ("removal", String::new()),
            // A writer who goes on at the end of the block.
            1 => ("tail", " ".to_owned()),
            _ => ("letter", "e".to_owned()),
        };
        let place = match i % 8 {
            6 => range,
            1 => range.end..range.end,
            _ => range.start + offset..range.start + offset,
        };
        let next = (what == "tail").then(|| (place.end + 1..place.end + 1, "e"));
        for (place, text) in std::iter::once((place, text.as_str())).chain(next) {
            let edit = Edit::new(&view, at, place, text);
            let now = Instant::now();
            let update = session.edit(edit)?;
            let ms = now.elapsed().as_secs_f64() * 1e3;
            view = update.snapshot;
            let how = match update.reflow {
                Reflow::Unchanged => "unchanged",
                Reflow::Paragraph => "paragraph",
                Reflow::Region => "region",
                _ => "publication",
            };
            let wrong = same(&view, &engine.compose(view.document())?);
            out.push(json!([kind, what, how, ms, wrong, index]));
        }
    }
    Ok(json!({"pages":pages,"edits":out}))
}

/// The time of a letter written in a title and taken away again, without
/// comparing the results. Returns the median in milliseconds.
pub(super) fn titles(engine: &Engine, doc: Document, count: usize) -> Result<Value> {
    let mut session = engine.session(doc)?;
    let now = Instant::now();
    let mut view = session.compose()?;
    let compose = now.elapsed().as_secs_f64() * 1e3;
    let at = view.document().chapter_count() / 2;
    let chapter = view.chapter(at).unwrap();
    let titles = (0..chapter.len()).filter(|&i| matches!(chapter.block(i).unwrap().kind, BlockKind::Heading(_)));
    let Some(index) = titles.max_by_key(|&i| chapter.block(i).unwrap().text.value.len()) else {
        return Ok(json!({"pages":view.page_count(),"compose":compose}));
    };
    let place = view.source(BlockId { chapter: at, index }).unwrap().bytes().end;
    let mut times = vec![];
    for i in 0..count {
        let (range, text) = if i % 2 == 0 { (place..place, "e") } else { (place..place + 1, "") };
        let now = Instant::now();
        view = session.edit(Edit::new(&view, at, range, text))?.snapshot;
        times.push(now.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    let passes = view.statistics().passes;
    Ok(json!({"pages":view.page_count(),"compose":compose,"edit":times[count / 2],"passes":passes}))
}
