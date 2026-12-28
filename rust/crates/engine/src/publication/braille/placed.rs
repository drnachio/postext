//! The figures and the tables that the print places from a `:ref`. The print
//! sets such a resource in the first free place after the text that cites it.
//! Braille has no such places: the resource is written once, after the block
//! with its first printed reference. One with a `::resource` anywhere in the
//! book stays there, at the first one.
use crate::{
    Block, BlockId, BlockKind, Manuscript, ParsedChapter, Result, Styles,
    composed::Side,
    exercises::{Exercises, overlay},
    layout::Outline,
    markup::{Inline, Text},
    runtime::Job,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::RangeInclusive,
    sync::Arc,
};

/// What the print places in another way than block by block.
#[derive(Default)]
pub(super) struct Placed {
    /// The resources to write after a block, the end of a box or the text of
    /// a note, in the order they are cited.
    after: BTreeMap<BlockId, Vec<Arc<str>>>,
    /// Each `::resource` of a figure that floats and is already placed. It is
    /// one more reference to it.
    repeated: BTreeSet<BlockId>,
}

fn opens(b: &Block, name: &str) -> bool {
    matches!(&b.kind, BlockKind::Begin(kind) if kind.as_ref() == name)
}

/// The index of the block that closes the container opened at `start`.
fn closing(chapter: &ParsedChapter, start: usize) -> usize {
    let mut depth = 0usize;
    for i in start..chapter.len() {
        match chapter.block(i).map(|b| &b.kind) {
            Some(BlockKind::Begin(_)) => depth += 1,
            Some(BlockKind::End(_)) => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    chapter.len().saturating_sub(1)
}

/// The blocks whose references the print sets: not those of a hint, of an
/// exercise laid over a page, or of a solution that is printed nowhere.
fn printed(chapter: &ParsedChapter, exercises: Option<&Exercises>, styles: &Styles) -> Vec<usize> {
    let mut lists = vec![];
    let mut any = false;
    for (i, b) in chapter.blocks().enumerate() {
        any |= opens(b, "exercise");
        if matches!(&b.kind, BlockKind::Directive(name) if name.as_ref() == "solutions") {
            lists.push((i, b.attrs.get("scope").is_some_and(|s| s == "book")));
        }
    }
    // With neither an exercise nor a list of solutions, the words of a
    // solution are text like any other.
    let plain = lists.is_empty() && !any;
    let mut out = vec![];
    let mut i = 0;
    while let Some(b) = chapter.block(i) {
        let solution = opens(b, "solution");
        if opens(b, "exercise") && overlay::asked(&b.attrs) {
            i = closing(chapter, i);
        } else if !plain && (solution || opens(b, "hint")) {
            let id = BlockId { chapter: chapter.number, index: i };
            let placement = exercises.filter(|_| solution).and_then(|all| Some(all.placement(all.at(id)?, styles)));
            let shown = match placement.unwrap_or("none") {
                "none" => false,
                "directive" => lists.iter().any(|&(at, book)| at > i && !book),
                _ => true,
            };
            if !shown {
                i = closing(chapter, i);
            }
        } else if b.footnote.is_none() {
            out.push(i);
        }
        i += 1;
    }
    out
}

/// The outermost boxes of a chapter.
fn boxes(chapter: &ParsedChapter) -> Vec<RangeInclusive<usize>> {
    let mut out: Vec<RangeInclusive<usize>> = vec![];
    for (i, b) in chapter.blocks().enumerate() {
        if opens(b, "callout") && out.last().is_none_or(|r| *r.end() < i) {
            out.push(i..=closing(chapter, i));
        }
    }
    out
}

/// The block after which a resource cited in block `at` is written: the end
/// of the box or of the list it is in, the text that a heading opens, or the
/// paragraph that goes on after a formula.
fn anchor(chapter: &ParsedChapter, boxes: &[RangeInclusive<usize>], mut at: usize) -> usize {
    let next = |mut i: usize| loop {
        i += 1;
        if chapter.block(i).is_none_or(|b| b.footnote.is_none()) {
            return i;
        }
    };
    let boxed = |i: usize| boxes.get(boxes.partition_point(|r| *r.end() < i)).filter(|r| r.contains(&i));
    while let Some(b) = chapter.block(at) {
        if let Some(range) = boxed(at) {
            return *range.end();
        }
        let mut i = next(at);
        let following = chapter.block(i).map(|b| &b.kind);
        if matches!(b.kind, BlockKind::Heading(_)) {
            loop {
                let Some(b) = chapter.block(i) else { return at };
                match &b.kind {
                    BlockKind::End(_) => return at,
                    BlockKind::Directive(name) if matches!(name.as_ref(), "references" | "bibliography") => return at,
                    BlockKind::Begin(_) if boxed(i).is_none() => {}
                    BlockKind::Directive(_) => {}
                    _ => break,
                }
                i = next(i);
            }
            at = i;
        } else if matches!(b.kind, BlockKind::ListItem(..)) && matches!(following, Some(BlockKind::ListItem(..))) {
            at = i;
        } else if matches!(following, Some(BlockKind::Math(_))) && chapter.block(next(i)).is_some_and(|b| b.continues) {
            at = next(i);
        } else {
            return at;
        }
    }
    at
}

/// The later `::resource`s of the resources that the print sets once: those
/// that float, and those set after the paragraph that cites them first. The
/// frames of a composed page set every one, and an image of Markdown stands
/// where it is written.
fn repeated(book: &Manuscript<'_>, outline: &Outline) -> BTreeSet<BlockId> {
    let mut out = BTreeSet::new();
    let (mut cited, mut set) = (BTreeSet::new(), BTreeSet::new());
    for chapter in book.chapters.iter() {
        let mut page = None;
        for (index, b) in chapter.blocks().enumerate() {
            if opens(b, "composedPage") {
                page = Some(closing(chapter, index));
            }
            if let BlockKind::Resource(key) = &b.kind {
                let made = b.model.as_deref().is_some_and(|m| m["kind"] != "figure");
                let resource = book.document.resource(key).filter(|_| !made);
                let once = resource.is_some_and(|r| match r.placement(book.document, "position").as_str() {
                    Some("here") => false,
                    Some("paragraph") => cited.contains(key),
                    _ => true,
                });
                if once && set.contains(key) && page.is_none_or(|end| index > end) {
                    out.insert(BlockId { chapter: chapter.number, index });
                }
                set.insert(key.clone());
            } else if b.footnote.is_none() {
                for span in b.text.spans.iter() {
                    let Inline::Reference(id) = &span.role else { continue };
                    let key = outline.resource_key(id).filter(|key| !id.starts_with('#') && !set.contains(*key));
                    cited.extend(key.cloned());
                }
            }
        }
    }
    out
}

impl Placed {
    pub(super) fn read(book: &Manuscript<'_>, outline: &Outline, styles: &Styles, job: &Job<'_>) -> Result<Self> {
        let mut out = Self { repeated: repeated(book, outline), ..Self::default() };
        let declared = book.chapters.iter().flat_map(|c| c.blocks()).filter_map(|b| match &b.kind {
            BlockKind::Resource(key) => Some(key.clone()),
            _ => None,
        });
        let mut done: BTreeSet<_> = declared.collect();
        let doc = book.document;
        let mut cited = |text: &Text, note: bool| {
            let mut keys = vec![];
            for span in text.spans.iter() {
                let Inline::Reference(cited) = &span.role else { continue };
                let Some(key) = outline.named_resource(cited).filter(|_| !cited.starts_with('#')) else { continue };
                if outline.elsewhere(key) {
                    continue;
                }
                let Some(resource) = doc.resource(key) else { continue };
                let position = resource.placement(doc, "position").as_str();
                if position == Some("here") || note && position == Some("paragraph") || !done.insert(key.clone()) {
                    continue;
                }
                keys.push(key.clone());
            }
            keys
        };
        // Where the solutions go is asked only of a book with exercises.
        let any = book.chapters.iter().any(|c| c.blocks().any(|b| opens(b, "exercise")));
        let read = || crate::exercises::resolve(&book.chapters, styles, |_| styles, doc.locale(), job.cancel);
        let exercises = any.then(read).transpose()?;
        for (c, chapter) in book.chapters.iter().enumerate() {
            job.cancel.check()?;
            let boxes = boxes(chapter);
            let mut called = vec![];
            for i in printed(chapter, exercises.as_ref(), styles) {
                let id = BlockId { chapter: c, index: i };
                let b = chapter.block(i).unwrap();
                let text = outline.title(id, b);
                called.extend(notes(text));
                let keys = cited(text, false);
                if !keys.is_empty() {
                    let index = anchor(chapter, &boxes, i);
                    out.after.entry(BlockId { chapter: c, index }).or_default().extend(keys);
                }
            }
            // The notes after the chapter are text of the page. No place
            // follows one at the foot of a column.
            if !outline.endnotes {
                continue;
            }
            let mut seen = BTreeSet::new();
            let mut i = 0;
            while let Some(key) = called.get(i).cloned() {
                i += 1;
                if !seen.insert(key.clone()) {
                    continue;
                }
                let Some(&id) = outline.notes.get(&(c, key)) else { continue };
                let Some(b) = chapter.block(id.index).filter(|b| b.footnote.is_some()) else { continue };
                called.extend(notes(&b.text));
                let keys = cited(&b.text, true);
                if !keys.is_empty() {
                    out.after.entry(id).or_default().extend(keys);
                }
            }
        }
        Ok(out)
    }

    pub(super) fn after(&self, id: BlockId) -> &[Arc<str>] {
        self.after.get(&id).map_or(&[], Vec::as_slice)
    }
    pub(super) fn is_repeated(&self, id: BlockId) -> bool {
        self.repeated.contains(&id)
    }
}

/// The notes that a text calls.
fn notes(text: &Text) -> impl Iterator<Item = Arc<str>> {
    text.spans.iter().filter_map(|s| match &s.role {
        Inline::Footnote(key) => Some(key.clone()),
        _ => None,
    })
}

/// The design that the print draws at a block: that of a heading, of the page
/// of a part, or of a composed page.
fn design<'a>(styles: &'a Styles, b: &Block) -> &'a Value {
    let settings = &*styles.settings;
    match &b.kind {
        BlockKind::Heading(n) => {
            let levels = settings["headings"]["levels"].as_array();
            let level =
                levels.and_then(|l| l.iter().find(|l| l["level"] == *n)).map_or(&Value::Null, |l| &l["advancedDesign"]);
            let named = crate::math::numbering::heading_style(b, settings).map(|(_, style)| &style["advancedDesign"]);
            let own = named.filter(|d| d.is_object()).unwrap_or(level);
            if own["enabled"] == true { &own["slot"]["elements"] } else { &Value::Null }
        }
        BlockKind::Begin(name) if name.as_ref() == "part" => &settings["parts"]["design"]["elements"],
        BlockKind::Begin(name) if name.as_ref() == "composedPage" => {
            let id = b.attrs.get("template").map_or("", String::as_str);
            styles.templates().resolve(id, Side::Base).map_or(&Value::Null, |t| &t.settings()["decoration"]["elements"])
        }
        _ => &Value::Null,
    }
}

/// What a design prints and the walk of the blocks does not meet: whether it
/// has described pictures, and words that a composed page takes from its
/// fence.
pub(super) fn drawn(book: &Manuscript<'_>, styles: &Styles, b: &Block) -> (bool, bool) {
    let elements = design(styles, b).as_array().map_or(&[][..], Vec::as_slice);
    let described = |v: &Value| v["altText"].as_str().is_some_and(|s| !s.trim().is_empty());
    let pictured = elements.iter().filter(|e| e["kind"] == "image" && e["decorative"] != true).any(|e| {
        let key = e["resourceId"].as_str().unwrap_or_default().trim();
        let key = match key.strip_prefix("{attr.").and_then(|k| k.strip_suffix('}')) {
            Some(name) => b.attrs.get(name).map_or("", String::as_str),
            None => key,
        };
        book.document.resource(key).is_some_and(|r| described(r.metadata()))
    });
    let words = |e: &Value| {
        let names = e["content"].as_str().unwrap_or_default().split("{attr.").skip(1).filter_map(|s| s.split_once('}'));
        names.into_iter().any(|(name, _)| b.attrs.get(name).is_some_and(|s| !s.trim().is_empty()))
    };
    let page = opens(b, "composedPage");
    (pictured, page && elements.iter().any(|e| e["kind"] == "text" && words(e)))
}
