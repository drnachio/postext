//! What a session keeps from one composition to the next, each thing in a
//! small book where it was once wrong. `kept_state/cases.json` has the books,
//! cut down from those of `migration/random`, and their edits. After each
//! edit the pages, the findings and the document tree are those of the same
//! text composed from nothing, and so is the tree that a reader holds.
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Edit, Engine, FontDescriptor, HeldTree, OpenOptions, Reflow, Snapshot,
};
use serde_json::{Value, json};
use std::ops::Range;

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            let Ok(bytes) = std::fs::read(format!("{FONTS}{file}-{name}.ttf")) else { continue };
            engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
        }
    }
    engine
}

fn book(config: &Value, chapters: &[&str]) -> Document {
    pictured(config, chapters, &json!([]))
}

fn pictured(config: &Value, chapters: &[&str], resources: &Value) -> Document {
    let name = |n: usize| format!("{n}.md");
    let listed: Vec<_> = (0..chapters.len()).map(|n| json!({"file":name(n),"title":format!("Chapter {n}")})).collect();
    let manifest = json!({"id":"kept","name":"Kept","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":listed,"config":config,"resources":resources});
    let chapters = chapters.iter().enumerate().map(|(n, text)| Chapter::new(name(n), format!("Chapter {n}"), *text));
    OpenOptions::default().from_parts(manifest, chapters.collect(), Default::default()).unwrap()
}

/// Move the places in the source as the reader of [HeldTree::update] does.
fn shift(value: &mut Value, moves: &[(u64, i64)], place: bool) {
    const PLACES: &[&str] = &[
        "sourceStart",
        "sourceEnd",
        "sourceMap",
        "attrSources",
        "titleSourceStart",
        "titleSourceEnd",
        "breakEnd",
        "headingSource",
        "atSource",
    ];
    match value {
        Value::Number(n) if place => {
            let Some(from) = n.as_u64() else { return };
            let to = moves.iter().fold(from, |p, (at, by)| if p >= *at { p.saturating_add_signed(*by) } else { p });
            *value = to.into();
        }
        Value::Array(list) => list.iter_mut().for_each(|v| shift(v, moves, place)),
        Value::Object(fields) => fields
            .iter_mut()
            .filter(|(key, _)| place || key.as_str() != "segments")
            .for_each(|(key, v)| shift(v, moves, place || PLACES.contains(&key.as_str()))),
        _ => {}
    }
}

/// The first difference between two trees, with its path.
fn differs(a: &Value, b: &Value, path: String) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<_> = x.keys().chain(y.keys()).collect();
            keys.into_iter().find_map(|k| differs(&a[k], &b[k], format!("{path}.{k}")))
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (a, b))| differs(a, b, format!("{path}[{i}]")))
        }
        (Value::Number(x), Value::Number(y)) if x.as_f64() == y.as_f64() => None,
        _ => (a != b).then(|| format!("{path}: {a:.80} / {b:.80}")),
    }
}

/// A session, the tree of its reader, and the engine that sets it anew.
struct Desk<'a> {
    engine: &'a Engine,
    session: postext_engine::Session,
    held: HeldTree,
    tree: Value,
}

impl<'a> Desk<'a> {
    fn new(engine: &'a Engine, doc: Document) -> Self {
        let mut session = engine.session(doc).unwrap();
        let first = session.compose().unwrap();
        Self { engine, session, held: HeldTree::new(&first), tree: first.document_tree() }
    }

    fn shown(&self) -> &Snapshot {
        self.session.snapshot().unwrap()
    }

    /// Make an edit, and compare all that comes out with a new composition.
    fn edit(&mut self, name: &str, chapter: usize, range: Range<usize>, text: &str) -> Reflow {
        let view = self.shown().clone();
        let update = self.session.edit(Edit::new(&view, chapter, range, text)).unwrap();
        self.held.edited(&update);
        let now = self.session.snapshot().unwrap();
        let mut tree = self.held.update(now);
        if let Some(moves) = tree.as_object_mut().unwrap().shift_remove("moves") {
            let moves = moves.as_array().unwrap().iter();
            let moves: Vec<_> = moves.map(|m| (m["at"].as_u64().unwrap(), m["delta"].as_i64().unwrap())).collect();
            for page in tree["pages"].as_array_mut().unwrap() {
                if let Some(index) = page.as_u64() {
                    *page = self.tree["pages"][index as usize].take();
                    shift(page, &moves, false);
                }
            }
        }
        self.tree = tree;
        let fresh = self.engine.compose(now.document()).unwrap();
        let whole = fresh.document_tree();
        assert_eq!(differs(&now.document_tree(), &whole, String::new()), None, "{name}: the pages");
        assert_eq!(differs(&self.tree, &whole, String::new()), None, "{name}: the tree of the reader");
        assert_eq!(now.diagnostics(), fresh.diagnostics(), "{name}: the findings");
        update.reflow
    }
}

#[test]
fn a_book_is_as_new_after_each_edit() {
    let engine = engine();
    let cases: Vec<Value> = serde_json::from_str(include_str!("kept_state/cases.json")).unwrap();
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let chapters: Vec<_> = case["chapters"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let mut desk = Desk::new(&engine, pictured(&case["config"], &chapters, &case["resources"]));
        for e in case["edits"].as_array().unwrap() {
            let number = |i: usize| e[i].as_u64().unwrap() as usize;
            // Then the edit is taken back.
            let source = desk.shown().document().chapter(number(0)).unwrap().source.clone();
            let old = source.slice(number(1)..number(2)).unwrap().into_owned();
            let text = e[3].as_str().unwrap();
            desk.edit(name, number(0), number(1)..number(2), text);
            desk.edit(name, number(0), number(1)..number(1) + text.len(), &old);
            desk.edit(name, number(0), number(1)..number(2), text);
        }
    }
}

/// The line of a poem counts from its first stanza, which can be on another
/// page, and a link tells the page of its title without printing it.
#[test]
fn a_page_tells_words_that_stand_on_another() {
    let engine = engine();
    let px = |v: f64| json!({"value":v,"unit":"px"});
    let margins = json!({"top":px(40.),"bottom":px(40.),"left":px(40.),"right":px(40.)});
    let config = json!({"page":{"width":px(400.),"height":px(300.),"margins":margins},"layout":{"layoutType":"single"},
        "bodyText":{"fontSize":px(16.),"lineHeight":px(20.)}});
    let more: String = (0..9).map(|n| format!("He will not see me here {n}.\n")).collect();
    let poem = format!(
        ":::verse{{numbered}}\nWhose woods these are I know.\nHis house is in the village.\n\n{more}\nAnd one more\nline.\n:::\n"
    );
    let mut desk = Desk::new(&engine, book(&config, &[&poem]));
    let at = poem.find("\n\nHe").unwrap();
    desk.edit("a line of a poem", 0, at..at, "\nThe third");

    let words = "The river carries fine sand along the bank where the older houses stand. ";
    let text = format!(
        "See [the end](#end) and :ref{{id=\"end\"}}.\n\n:::pagebreak\n\n{}\n\n## The end {{#end}}\n\nLast words.\n",
        words.trim_end()
    );
    let mut desk = Desk::new(&engine, book(&config, &[&text]));
    let at = text.find("\n\n## The end").unwrap();
    let pages = desk.shown().page_count();
    desk.edit("a link to a title that moves", 0, at..at, &format!(" {}", words.repeat(12).trim_end()));
    assert!(desk.shown().page_count() > pages, "{pages}, then {}", desk.shown().page_count());
}

/// A letter in a long book with balanced columns stays a short way: the
/// steps that the whole book takes do not call the whole book back.
#[test]
fn a_letter_in_a_balanced_book_keeps_the_other_chapters() {
    let engine = engine();
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    let chapter = |n: usize| {
        let part = |i: usize| {
            format!(
                "## Section {i}\n\nPlace {i} marks {}.\n\n- one\n- two\n\nClosing {}.\n\n",
                words.repeat(2 + (i * 5 + n) % 5).trim_end(),
                words.repeat(1 + i % 4).trim_end()
            )
        };
        format!("# Survey {n}\n\n{}", (0..12).map(part).collect::<String>())
    };
    let chapters: Vec<_> = (0..5).map(chapter).collect();
    let texts: Vec<_> = chapters.iter().map(String::as_str).collect();
    let config = json!({"layout":{"layoutType":"double"}});
    let mut desk = Desk::new(&engine, book(&config, &texts));
    let mut ways = vec![];
    for n in 0..12 {
        let at = chapters[2].match_indices("river").nth(n * 2).unwrap().0;
        ways.push(desk.edit("a letter", 2, at..at, "e"));
        ways.push(desk.edit("the letter taken back", 2, at..at + 1, ""));
    }
    let short = ways.iter().filter(|way| **way != Reflow::Publication).count();
    assert!(short >= ways.len() * 3 / 4, "{ways:?}");
}

/// A title that a composed page has outside its frames goes after the page,
/// on the sheets of its own section, and the text before it stays on the
/// sheets of the section before. 1.x sets the same pages.
#[test]
fn a_title_outside_the_frames_takes_its_own_sheets() {
    let config = json!({"pageTemplates":[{"id":"p","frames":[{"name":"b"}]}],
        "headingStyles":[{"id":"s","margins":{"top":{"value":70,"unit":"mm"}}}]});
    let text = "## the {style=s}\n\n::::page{template=\"p\"}\nTide the river.\n\n# At a wide mouth where\n\nAfter it.\n\n\
        :::frame{slot=\"b\"}\nInside.\n:::\n::::\n\nLast words.\n";
    let tree = engine().compose(&book(&config, &[text])).unwrap().document_tree();
    let blocks = |page: &Value| {
        let columns = page["columns"].as_array().unwrap().iter();
        let blocks = columns.flat_map(|c| c["blocks"].as_array().unwrap());
        blocks
            .map(|b| {
                (b["lines"][0]["text"].as_str().unwrap().trim().to_owned(), b["bbox"]["y"].as_f64().unwrap().round())
            })
            .collect::<Vec<_>>()
    };
    let pages: Vec<_> = tree["pages"].as_array().unwrap().iter().map(blocks).collect();
    let line = |text: &str, y: f64| (text.to_owned(), y);
    assert_eq!(
        pages,
        [
            vec![line("the", 827.)],
            vec![],
            vec![line("Tide the river.", 827.)],
            vec![],
            vec![line("At a wide mouth", 236.), line("After it.", 486.)],
            vec![line("Last words.", 236.)],
        ]
    );
}

/// The names of the cited authors are not divided. An edit that changes them
/// and is cancelled leaves nothing of its own to the edits after it.
#[test]
#[cfg(feature = "csl")]
fn a_cancelled_edit_leaves_the_names_of_the_authors() {
    let engine = engine();
    let px = |v: f64| json!({"value":v,"unit":"px"});
    let margins = json!({"top":px(40.),"bottom":px(40.),"left":px(40.),"right":px(40.)});
    let config = json!({"page":{"width":px(300.),"height":px(500.),"margins":margins},"layout":{"layoutType":"single"},
        "bodyText":{"fontSize":px(16.),"lineHeight":px(20.)},"citations":{"hyphenateNames":false}});
    let words: String = (0..12).map(|n| format!("{} Rheinberger wrote it. ", "So ".repeat(n))).collect();
    let text = format!(
        "{words}\n\nA work [@one].\n\n:::references{{format=bibtex}}\n@book{{one,\n  title = {{Things}},\n  author = {{Rheinberger, Hans}},\n  year = {{1997}},\n}}\n:::\n"
    );
    let at = text.find("Rheinberger, Hans").unwrap();
    let whole = engine.compose(&book(&config, &[&text])).unwrap().document_tree().to_string();
    let other = text.replace("Rheinberger, Hans", "Smith, Hans");
    let divided = engine.compose(&book(&config, &[&other])).unwrap().document_tree().to_string();
    assert!(!whole.contains("Rhein-") && divided.contains("Rhein-"), "the names must change the lines");
    let mut stopped = 0;
    for (steps, letter) in (1..20).flat_map(|n| [(n, false), (n, true)]) {
        let mut desk = Desk::new(&engine, book(&config, &[&text]));
        let view = desk.shown().clone();
        let (cancel, mut left) = (postext_engine::CancellationToken::new(), steps);
        let edit = Edit::new(&view, 0, at..at + "Rheinberger".len(), "Smith");
        let done = desk.session.edit_with(edit, &cancel, |_| {
            left -= 1;
            if left == 0 {
                cancel.cancel();
            }
        });
        if done.is_ok() {
            break;
        }
        stopped += 1;
        if letter {
            desk.edit("a letter after a cancelled edit", 0, 1..1, "o");
        }
        let at = at + usize::from(letter);
        desk.edit("the cancelled edit", 0, at..at + "Rheinberger".len(), "Smith");
    }
    assert!(stopped > 2, "{stopped}");
    // The words stand in another chapter than the work.
    let mut desk = Desk::new(&engine, book(&config, &[&words, &text[words.len()..]]));
    let at = at - words.len();
    desk.edit("a name in another chapter", 1, at..at + "Rheinberger".len(), "Smith");
    desk.edit("the name again", 1, at..at + "Smith".len(), "Rheinberger");
}
