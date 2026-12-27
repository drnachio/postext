//! Long sequences of edits taken at random from a seed. Whatever a session
//! keeps, its pages are those of the same text composed from nothing, with
//! any number of workers, after a cancelled or a stale edit, and when the
//! words of figures and tables change between edits.
//!
//! `POSTEXT_SEQUENCES=n` multiplies the edits and `POSTEXT_SEED=n` changes the
//! places, for a longer run than the one of every day.
use postext_engine::{
    BlockId, CancellationToken, Chapter, Document, Edit, Engine, Error, FontDescriptor, OpenOptions, Reflow,
    ResourceField, ResourceTarget, Session, Snapshot,
};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, ops::Range, sync::Arc};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
const WORDS: &str = "the river carries fine sand along the bank where the older houses stand and the road turns north ";

struct Random(u64);
impl Random {
    fn new(seed: u64) -> Self {
        let own = std::env::var("POSTEXT_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0_u64);
        Self(seed ^ own.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n.max(1)
    }
    fn pick<'a, T: ?Sized>(&mut self, list: &[&'a T]) -> &'a T {
        list[self.below(list.len())]
    }
}
fn times(n: usize) -> usize {
    n * std::env::var("POSTEXT_SEQUENCES").ok().and_then(|s| s.parse().ok()).unwrap_or(1)
}

fn engine(threads: usize) -> Engine {
    let mut e = Engine::new();
    for (family, weight, italic, file) in [
        ("EB Garamond", 400, false, "EBGaramond-400.ttf"),
        ("EB Garamond", 700, false, "EBGaramond-700.ttf"),
        ("EB Garamond", 400, true, "EBGaramond-400i.ttf"),
        ("Open Sans", 600, false, "OpenSans-600.ttf"),
    ] {
        let bytes = std::fs::read(format!("{FONTS}{file}")).unwrap();
        e.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
    }
    e.options_mut().threads = threads;
    e
}

/// The first thing in which two compositions differ.
fn apart(a: &Snapshot, b: &Snapshot) -> Option<String> {
    if a.page_count() != b.page_count() {
        return Some(format!("{} pages for {}", a.page_count(), b.page_count()));
    }
    if let Some((p, q)) = a.pages().zip(b.pages()).find(|(p, q)| p != q) {
        let (x, y) = (format!("{p:?}"), format!("{q:?}"));
        let at = x.bytes().zip(y.bytes()).take_while(|(x, y)| x == y).count().saturating_sub(120);
        let near = |s: &str| s.chars().skip(at).take(240).collect::<String>();
        return Some(format!("page {}: {} / {}", p.index, near(&x), near(&y)));
    }
    if a.diagnostics() != b.diagnostics() {
        return Some("findings".into());
    }
    if !a.anchors().eq(b.anchors()) {
        return Some("destinations".into());
    }
    for chapter in 0..a.document().chapter_count() {
        let (x, y) = (a.chapter(chapter).unwrap(), b.chapter(chapter).unwrap());
        if x.len() != y.len() {
            return Some(format!("blocks of chapter {chapter}"));
        }
        for index in 0..x.len() {
            let id = BlockId { chapter, index };
            if x.block(index) != y.block(index) || a.source(id) != b.source(id) || a.locations(id) != b.locations(id) {
                return Some(format!("chapter {chapter} block {index}"));
            }
        }
    }
    None
}

/// A chapter with all that depends on other pages: titles, notes, lists,
/// boxes, figures after their citation and references to other chapters.
fn chapter(n: usize, sections: usize) -> String {
    let mut s = format!("# The survey of year {n} {{#year-{n}}}\n\n");
    for i in 0..sections {
        let _ = write!(s, "## Part {i} of {n} {{#part-{n}-{i}}}\n\n");
        for p in 0..3 {
            let _ = write!(s, "Place {i} {p} marks {}.", WORDS.repeat(2 + (i * 5 + p * 3 + n) % 5).trim_end());
            if p == 1 {
                let _ = write!(s, " It was *measured* twice[^{i}], see :ref{{id=\"year-{}\"}}.", (n + 1) % 3);
            }
            s.push_str("\n\n");
        }
        match i % 3 {
            0 => s.push_str("- first point about the sand\n- second point\n\n1. One\n2. Two\n\n"),
            1 => s.push_str(":::callout\nA remark with **strong** words.\n:::\n\n"),
            _ => s.push_str(":::verse\nA line of a poem\nand the next\n\nAnother stanza\n:::\n\n"),
        }
        let _ = write!(s, "[^{i}]: By two parties, in {n}.\n\n");
    }
    s
}

/// What the edits write. Most of it is text, and the rest opens, closes or
/// breaks something.
const PIECES: &[&str] = &[
    "e",
    "sand",
    " more words",
    "Été, 1.",
    "a\u{301}",
    "😀",
    "漢字",
    "\n\n",
    "\n\n",
    "\r\n",
    "*",
    "**a**",
    "`",
    "# ",
    "\n\n## New title\n\n",
    "- ",
    "[^0]",
    ":ref{id=\"part-1-0\"}",
    ":ref{id=\"nobody\"}",
    "$x^2$",
    "$",
    ":::",
    "{",
    "|",
    "\n\n:::pagebreak\n\n",
    "\n\n:::callout\nInside.\n:::\n\n",
    ":index[term]{term=\"a\"}",
    "\u{ad}",
    " ",
];

/// A range of a few letters at a random place, and what takes its place.
fn random_edit(random: &mut Random, doc: &Document, wide: &str) -> (usize, Range<usize>, String) {
    let chapter = random.below(doc.chapter_count());
    let text = doc.chapter(chapter).unwrap().source.text().into_owned();
    let mut start = random.below(text.len() + 1);
    let long = match random.below(12) {
        0..=5 => 0,
        6..=9 => random.below(4),
        10 => random.below(40),
        _ => random.below(900),
    };
    let mut end = (start + long).min(text.len());
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    while !text.is_char_boundary(end) {
        end += 1;
    }
    let new = match random.below(14) {
        0 => String::new(),
        1 => WORDS.repeat(1 + random.below(6)),
        2 if !wide.is_empty() => wide.into(),
        _ => random.pick(PIECES).into(),
    };
    (chapter, start..end, new)
}

fn survey(sections: usize, config: serde_json::Value) -> Document {
    let texts = (0..3).map(|n| Chapter::new(format!("{n}.md"), format!("{n}"), chapter(n, sections))).collect();
    Document::book("Survey", "en", texts, config).unwrap()
}

#[test]
fn one_and_five_workers_make_the_same_edits() {
    let config = json!({"layout":{"layoutType":"double"},"footnotes":{"numbering":"page"}});
    let doc = survey(16, config);
    let units: usize = (0..3).map(|n| doc.chapter(n).unwrap().source.len().utf16).sum();
    // Fewer than 24,000 units are set by one worker, whatever is asked for.
    assert!(units > 48_000, "{units}");
    let engines = [engine(1), engine(5)];
    let mut sessions = engines.each_ref().map(|e| e.session(doc.clone()).unwrap());
    let mut views = sessions.each_mut().map(|s| s.compose().unwrap());
    assert_eq!(apart(&views[0], &views[1]), None);
    // A text that has to be shared among the workers again.
    let wide = format!("\n\n{}\n\n", format!("{}.\n\n", WORDS.repeat(3).trim_end()).repeat(100));
    assert!(wide.len() > 24_000);
    let mut random = Random::new(0x5eed_0001);
    let mut ways = BTreeMap::<String, usize>::new();
    for n in 0..times(24) {
        let (chapter, range, text) = random_edit(&mut random, views[0].document(), if n % 8 == 3 { &wide } else { "" });
        // One round in eight has the long text for certain.
        let text = if n % 8 == 3 { wide.clone() } else { text };
        let what = format!("edit {n}: {chapter} {range:?} {:?}", text.chars().take(30).collect::<String>());
        let mut updates =
            [0, 1].map(|i| sessions[i].edit(Edit::new(&views[i], chapter, range.clone(), &text)).unwrap());
        assert_eq!(updates[0].reflow, updates[1].reflow, "{what}");
        assert_eq!(updates[0].damage, updates[1].damage, "{what}");
        *ways.entry(format!("{:?}", updates[0].reflow)).or_default() += 1;
        if n % 8 == 3 {
            // Taken away at once, so that the book keeps its size.
            views = updates.each_ref().map(|u| u.snapshot.clone());
            assert_eq!(apart(&views[0], &views[1]), None, "{what}");
            let written = updates[0].after.bytes();
            updates = [0, 1].map(|i| sessions[i].edit(Edit::new(&views[i], chapter, written.clone(), "")).unwrap());
        }
        views = updates.map(|u| u.snapshot);
        assert_eq!(apart(&views[0], &views[1]), None, "{what}");
        if n % 4 == 0 || n % 8 == 3 {
            let clean = engines[n / 4 % 2].compose(views[0].document()).unwrap();
            assert_eq!(apart(&views[0], &clean), None, "{what}");
        }
    }
    println!("{ways:?}");
    // A session that composes all of it each time would pass the rest.
    assert!(ways.keys().any(|way| way == "Paragraph" || way == "Region"), "{ways:?}");
}

/// Two figures, one of them cited late, and two tables.
fn atlas() -> Document {
    let mut texts = vec![chapter(0, 3), chapter(1, 3), chapter(2, 3)];
    texts[0].push_str("The plan is :ref{id=\"plan\"} and the hours are :ref{id=\"hours\"}.\n\n");
    texts[1].push_str("::resource{id=\"prices\"}\n\nSee :ref{id=\"map\"} before :ref{id=\"hours\"}.\n\n");
    texts[2].push_str(":::toc{of=\"figure\"}\n:::\n\n");
    let list: Vec<_> = (0..3).map(|n| json!({"file":format!("{n}.md"),"title":format!("{n}")})).collect();
    let figure = |id: &str| {
        json!({"id":id,"kind":"svg","typeId":"figure","caption":format!("The {id} of the valley"),
            "note":"Drawn on the spot.","altText":format!("A {id}"),"svg":{"fileId":"map.svg","width":100,"height":60}})
    };
    let rows = |n: usize| -> Vec<Vec<_>> {
        (0..n).map(|r| (0..3).map(|c| json!({"content":format!("Cell {r} {c}")})).collect()).collect()
    };
    let table = |id: &str, n: usize| {
        json!({"id":id,"kind":"table","typeId":"table","caption":format!("Table of {id}"),"note":"Of a week.",
            "table":{"model":{"headerRowCount":1,"rows":rows(n)}}})
    };
    let manifest = json!({"name":"Atlas","version":2,"id":"atlas","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","chapters":list,"config":{"layout":{"layoutType":"double"},"bodyText":{"hyphenation":{"locale":"en-us"}}},
        "resources":[figure("map"),figure("plan"),table("hours", 6),table("prices", 14)]});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='60'><path d='M0 0H100V60z'/></svg>";
    let files = BTreeMap::from([("map.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    let chapters = texts.into_iter().enumerate().map(|(n, s)| Chapter::new(format!("{n}.md"), format!("{n}"), s));
    OpenOptions::default().from_parts(manifest, chapters.collect(), files).unwrap()
}

#[test]
fn words_of_figures_and_tables_change_between_edits() {
    for threads in [1, 5] {
        let e = engine(threads);
        let mut random = Random::new(0x5eed_0002 + threads as u64);
        let mut session = e.session(atlas()).unwrap();
        let mut view = session.compose().unwrap();
        assert!(view.pages().flat_map(|p| p.floats()).count() > 0, "the figures find a place");
        let mut before: Vec<(ResourceTarget, String, Snapshot)> = vec![];
        for n in 0..times(16) {
            let what;
            if n % 3 == 0 || before.len() > 2 {
                // The session of a document with other resources is a new one.
                let (target, text) = if before.len() > 2 {
                    let (target, text, _) = before.pop().unwrap();
                    (target, text)
                } else {
                    let cell = ResourceField::Cell { row: random.below(6), column: random.below(3) };
                    let (id, field) = match random.below(6) {
                        0 => ("map", ResourceField::Caption),
                        1 => ("plan", ResourceField::Note),
                        2 => ("plan", ResourceField::Alt),
                        3 => ("hours", ResourceField::Caption),
                        4 => ("hours", cell),
                        _ => ("prices", cell),
                    };
                    let target = ResourceTarget::new(id, field);
                    let old = target.text(view.document()).unwrap().to_owned();
                    let at = random.below(old.len() + 1);
                    let at = (0..=at).rev().find(|&i| old.is_char_boundary(i)).unwrap();
                    let long = WORDS.repeat(4);
                    let new = random.pick(&["é", " *slanted* words", &long, "$x^2$", " 漢", "**", ""]);
                    let text = format!("{}{new}{}", &old[..at], &old[at..]);
                    before.push((target.clone(), old, view.clone()));
                    (target, text)
                };
                what = format!("{threads} workers, change {n}: {target:?} {text:?}");
                let old = target.text(view.document()).unwrap().len();
                let doc = view.document().replace_resource(&target, 0..old, &text).unwrap();
                assert_eq!(target.text(&doc), Some(text.as_str()), "{what}");
                session = e.session(doc).unwrap();
                view = session.compose().unwrap();
                // The same as a book saved with those words and opened again.
                let saved = Document::from_bundle(&view.document().to_bundle().unwrap()).unwrap();
                assert_eq!(apart(&view, &e.compose(&saved).unwrap()), None, "{what}");
            } else {
                // Text around the figures, and citations that come and go.
                let (chapter, range, text) = random_edit(&mut random, view.document(), "");
                let text = match random.below(5) {
                    0 => ":ref{id=\"plan\"} ".to_owned(),
                    1 => "\n\n::resource{id=\"map\"}\n\n".to_owned(),
                    _ => text,
                };
                what = format!("{threads} workers, edit {n}: {chapter} {range:?} {text:?}");
                view = session.edit(Edit::new(&view, chapter, range, &text)).unwrap().snapshot;
            }
            assert_eq!(apart(&view, &e.compose(view.document()).unwrap()), None, "{what}");
        }
        // The older results still have the words they were composed with.
        for (target, text, old) in before {
            assert_eq!(target.text(old.document()), Some(text.as_str()));
            assert_eq!(apart(&old, &e.compose(old.document()).unwrap()), None);
        }
    }
}

/// Ask for an edit and cancel it at its `stop`th report. True when it was
/// cancelled, and then nothing has changed.
fn cancelled(session: &mut Session, view: &Snapshot, edit: Edit<'_>, stop: usize) -> bool {
    let cancel = CancellationToken::new();
    let mut seen = 0;
    let result = session.edit_with(edit, &cancel, |_| {
        seen += 1;
        if seen > stop {
            cancel.cancel();
        }
    });
    match result {
        Err(error) => {
            assert_eq!(error, Error::Cancelled);
            assert_eq!(session.document().revision(), view.revision());
            let kept = session.snapshot().unwrap();
            assert!(kept.pages().zip(view.pages()).all(|(a, b)| std::ptr::eq(a, b)));
            assert_eq!(kept.page_count(), view.page_count());
            true
        }
        Ok(_) => false,
    }
}

#[test]
fn cancelled_and_stale_edits_leave_no_trace() {
    for threads in [1, 5] {
        let e = engine(threads);
        let mut random = Random::new(0x5eed_0003 + threads as u64);
        let doc = survey(9, json!({"layout":{"layoutType":"double"}}));
        let units: usize = (0..3).map(|n| doc.chapter(n).unwrap().source.len().utf16).sum();
        assert!(units > 24_000, "{units}");
        let mut session = e.session(doc).unwrap();
        let mut view = session.compose().unwrap();
        let mut older = view.clone();
        let (mut stopped, mut refused) = (0, 0);
        for n in 0..times(40) {
            let (chapter, range, text) = random_edit(&mut random, view.document(), "");
            let what = format!("{threads} workers, edit {n}: {chapter} {range:?} {text:?}");
            let edit = Edit::new(&view, chapter, range.clone(), &text);
            match random.below(4) {
                0 | 1 => {
                    let stop = random.below(6);
                    // An edit too short to be cancelled counts as made.
                    if !cancelled(&mut session, &view, edit.clone(), stop) {
                        older = view;
                        view = session.snapshot().unwrap().clone();
                        assert_eq!(apart(&view, &e.compose(view.document()).unwrap()), None, "{what}");
                        continue;
                    }
                    stopped += 1;
                }
                2 if older.revision() != view.revision() => {
                    let late = Edit::new(&older, 0, 0..0, &text);
                    assert_eq!(session.edit(late.clone()).unwrap_err(), Error::StaleRevision, "{what}");
                    assert_eq!(session.preview(late).unwrap_err(), Error::StaleRevision, "{what}");
                    let end = view.document().chapter(chapter).unwrap().source.len().utf8;
                    let past = Edit::new(&view, chapter, end..end + 1, "x");
                    assert_eq!(session.edit(past).unwrap_err(), Error::InvalidPosition, "{what}");
                    refused += 1;
                }
                // A prediction is not a commit either.
                _ => drop(session.preview(edit.clone()).unwrap()),
            }
            assert_eq!(session.document().revision(), view.revision());
            let update = session.edit(edit).unwrap();
            if update.reflow != Reflow::Unchanged {
                older = view;
            }
            view = update.snapshot;
            if n % 3 == 0 || n + 1 == times(40) {
                assert_eq!(apart(&view, &e.compose(view.document()).unwrap()), None, "{what}");
            }
        }
        assert!(stopped > 5 && refused > 2, "{stopped} cancelled, {refused} refused");
    }
}
