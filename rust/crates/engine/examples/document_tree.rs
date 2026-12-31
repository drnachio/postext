//! Write the document tree of 1.x for each case of a file, one JSON line
//! each, in the faces of the command-line package.
//! `migration/tree/reference.mjs` writes the same file from 1.x, and
//! `migration/tree/compare.py` compares both. A third argument names the
//! only case to write.
//!
//! With `--check-frames` verify chapter-local frame addresses and resolve
//! the links against the live snapshot, including after edits.
//!
//! With `EDITS=n` each case is edited n times instead, and the tree that
//! [HeldTree] brings up to date is compared with the one written whole.
//! With `WIDE=1` too, the edits also remove, copy and repeat passages and
//! blocks, change fences and attributes, and take earlier edits back, in any
//! chapter of a book. A case can have its own `edits`, each
//! `[chapter, from, to, text]` with places in bytes, and `TRACE=1` prints
//! those of a case so.
//!
//! A file `*.jsonl` has one case in each line and is set in every pinned
//! face, those of the published books too, found in `POSTEXT_NAMED_FONTS`.
//! `POSTEXT_BOOK_FACES` names a list of the faces of one book, which take
//! the place of the pinned faces of their families.
//!
//! With `--scores` it writes instead the music each case waits for, which
//! `migration/tree/scores.mjs` draws into the cases. With `--findings` it
//! writes only what the composition found out about each case. With `--pdf`
//! it writes the printed pages, `OUT/<number of the case>.pdf`, each picture
//! as a white point: `migration/tree/glyphs.py` compares their letters.
//!
//! A case may be a whole book: `chapters` in the place of `markdown`, each
//! with its `file`, `title` and `markdown`, and `start` as in a manifest.
use postext_engine::{
    CONFIG_VERSION, Chapter, Edit, Engine, EngravedSystem, Engraving, FontDescriptor, HeldTree, OpenOptions,
};
use serde_json::{Value, json};
use std::io::{BufWriter, Write};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

#[path = "support/library.rs"]
mod library;
use library::{face, library};

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            let Ok(bytes) = std::fs::read(format!("{ROOT}packages/postext-cli/fonts/{file}-{name}.ttf")) else {
                continue;
            };
            engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
        }
    }
    let faces = std::fs::read_to_string(format!("{ROOT}rust/migration/openers/comic-faces.json")).unwrap();
    for item in serde_json::from_str::<Vec<Value>>(&faces).unwrap() {
        if item["family"] == "Bangers" || item["family"] == "Comic Neue" {
            face(&mut engine, &item, &format!("{ROOT}{}", item["file"].as_str().unwrap()));
        }
    }
    engine
}

/// Move the places in the source from `at` on, as the reader of
/// [HeldTree::update] does.
fn shift(value: &mut Value, moves: &[(f64, f64)], place: bool) {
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
            let from = n.as_f64().unwrap();
            let to = moves.iter().fold(from, |p, (at, delta)| if p >= *at { p + delta } else { p });
            if to != from {
                *value = json!(to as i64);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| shift(v, moves, place)),
        Value::Object(fields) => fields
            .iter_mut()
            .filter(|(key, _)| place || key.as_str() != "segments")
            .for_each(|(key, v)| shift(v, moves, place || PLACES.contains(&key.as_str()))),
        _ => {}
    }
}

/// The first difference between two values, with its path.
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
        _ => (a != b).then(|| {
            let cut = |v: &Value| v.to_string().chars().take(80).collect::<String>();
            format!("{path}: {} / {}", cut(a), cut(b))
        }),
    }
}

/// A place for an edit in a text, what it replaces and what it writes. `all`
/// adds those of `WIDE=1` to the letters.
fn change(text: &str, all: bool, next: &mut dyn FnMut(usize) -> usize) -> (std::ops::Range<usize>, String) {
    let whole = |mut at: usize| {
        at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let at = whole(next(text.len()));
    let kind = if all { next(16) } else { 8 };
    if kind < 6 {
        // A block with the blank line after it.
        let from = text[..at].rfind("\n\n").map_or(0, |n| n + 2);
        let to = text[at..].find("\n\n").map_or(text.len(), |n| at + n + 2).max(from);
        let length = next(300);
        let passage = whole(at)..whole(at + length);
        let target = whole(next(text.len()));
        let start = text[..target].rfind("\n\n").map_or(0, |n| n + 2);
        return match kind {
            0 => (passage, String::new()),
            1 => (target..target, text[passage].into()),
            2 => (from..to, String::new()),
            3 => (start..start, text[from..to].into()),
            4 => (from..from, format!("{}\n\n", text[passage].replace('\n', " ").trim())),
            _ => {
                let end = whole(target + next(200)).max(target);
                (target..end, text[passage].into())
            }
        };
    }
    // The fences, and the lines with attributes, one of them changed.
    let rows = || text.split_inclusive('\n').scan(0, |n, row| Some((std::mem::replace(n, *n + row.len()), row)));
    let marked: Vec<_> = rows().filter(|(_, row)| row.starts_with(":::") || row.contains('{')).collect();
    if kind < 8 && !marked.is_empty() {
        let (from, row) = marked[next(marked.len())];
        let inside = row.trim_end();
        let words: Vec<_> = inside.match_indices([' ', '{']).map(|(n, _)| n + 1).collect();
        return match next(6) {
            0 => (from..from + row.len(), String::new()),
            1 => (from..from, "\n".into()),
            2 | 3 if !words.is_empty() => {
                // An attribute or a word of the line goes.
                let a = from + words[next(words.len())];
                let b = text[a..].find([' ', '}', '\n']).map_or(text.len(), |n| a + n);
                (a..b, String::new())
            }
            4 if inside.contains('{') => {
                let more = ["placement=top ", "span=page ", "wrap=left ", "width=0.4 ", "count=3 ", "number=II "];
                let a = from + inside.find('{').unwrap() + 1;
                (a..a, more[next(more.len())].into())
            }
            _ => {
                let a = from + whole(from + next(inside.len() + 1)).saturating_sub(from).min(inside.len());
                let b = a + text[a..].chars().next().map_or(0, char::len_utf8);
                (a..b, if next(2) == 0 { "" } else { "2" }.into())
            }
        };
    }
    let gone = text[at..].chars().next().map_or(0, char::len_utf8);
    match next(8) {
        0 => (at..at + gone, String::new()),
        1 => (at..at, " ".into()),
        2 => (at..at, "\n\n".into()),
        3 => (at..at + gone, "z".into()),
        _ => (at..at, "e".into()),
    }
}

/// An id may occur in multiple chapters and in both views of one frame
/// across the fold. A second owner within a chapter makes lookup ambiguous.
fn check_frames(key: &str, view: &postext_engine::Snapshot) {
    let mut owners = std::collections::BTreeMap::new();
    for page in view.pages() {
        let Some(sheet) = &page.composed else { continue };
        let chapter = sheet.first.chapter;
        for frame in sheet.frames.iter() {
            if frame.facing.is_some() {
                let (owner, original, _) = view.frame_owner(page.index, &frame.name).expect(key);
                assert_ne!(owner.index, page.index, "{key}");
                assert_eq!(frame.id, original.id, "{key}");
                continue;
            }
            let here = (chapter, &frame.id);
            let old = owners.insert(here, (page.index, &frame.name));
            assert!(old.is_none(), "{key}: {here:?} on page {} was already at {old:?}", page.index);
            for (id, other, target) in [
                (&frame.continues_to, frame.continues_to_chapter, view.frame_successor(page.index, &frame.name)),
                (&frame.continued_from, frame.continued_from_chapter, view.frame_predecessor(page.index, &frame.name)),
            ] {
                let expected = id.as_ref().map(|id| (other.unwrap_or(chapter), id));
                assert_ne!(expected, Some(here), "{key}: self-link on page {}", page.index);
                let found = target.map(|(p, f)| (p.composed.as_ref().unwrap().first.chapter, &f.id));
                assert_eq!(found, expected, "{key}: {here:?} on page {}", page.index);
            }
        }
    }
}

/// Edit each case `count` times at places that depend on its number only,
/// and compare the tree brought up to date with the one written whole, and
/// the edited pages and findings with those of a new composition.
fn edits(engine: &Engine, case: &Value, doc: postext_engine::Document, count: usize, frames: bool) {
    let key = case["key"].as_str().unwrap();
    let listed = case["edits"].as_array();
    let count = listed.map_or(count, Vec::len);
    let mut session = engine.session(doc).unwrap();
    let Ok(first) = session.compose() else { return };
    if frames {
        check_frames(key, &first);
    }
    let mut held = HeldTree::new(&first);
    let mut tree = first.document_tree();
    let mut seed = key.bytes().fold(7u64, |n, b| n.wrapping_mul(31).wrapping_add(b.into()));
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % most.max(1)
    };
    let (mut kept, mut all) = (0, 0);
    let [wide, trace] = ["WIDE", "TRACE"].map(|name| std::env::var_os(name).is_some());
    let mut done = Vec::<(usize, std::ops::Range<usize>, String)>::new();
    for n in 0..count {
        let view = session.snapshot().unwrap().clone();
        let chapter = if wide { next(view.document().chapter_count()) } else { 0 };
        let source = view.document().chapter(chapter).unwrap().source.clone();
        let text = source.slice(0..source.len().utf8).unwrap().into_owned();
        // Now and then the writer takes the last edit back.
        let taken = if listed.is_none() && wide && next(6) == 0 { done.pop() } else { None };
        let back = taken.is_some();
        let taken = taken.or_else(|| {
            let e = &listed?[n];
            let number = |i: usize| e[i].as_u64().unwrap() as usize;
            Some((number(0), number(1)..number(2), e[3].as_str().unwrap().to_owned()))
        });
        let (chapter, range, put) = taken.unwrap_or_else(|| {
            let (range, put) = change(&text, wide, &mut next);
            (chapter, range, put)
        });
        let old = view.document().chapter(chapter).unwrap().source.slice(range.clone()).unwrap().into_owned();
        let update = session.edit(Edit::new(&view, chapter, range.clone(), &put));
        let shown: String = put.chars().take(60).collect();
        if trace {
            println!("{key} makes {}", json!([chapter, range.start, range.end, put]));
        }
        let (at, end, put) = (range.start, range.end, put.len());
        let told = match update {
            Ok(update) => {
                held.edited(&update);
                format!("{chapter} at {at}..{end} {shown:?} ({:?})", update.reflow)
            }
            Err(e) => {
                // What the session refuses, a new composition refuses.
                if wide
                    && let Ok(doc) = view.document().replace(chapter, range, &shown)
                    && shown.len() == put
                    && engine.compose(&doc).is_ok()
                {
                    println!("{key} edit {n} in {chapter} at {at}..{end} {shown:?}: refused {e}");
                }
                continue;
            }
        };
        if !back {
            done.push((chapter, at..at + put, old));
        }
        if frames {
            check_frames(key, session.snapshot().unwrap());
        }
        // Now and then the reader misses a state.
        if listed.is_none() && next(5) == 0 && n + 1 < count {
            continue;
        }
        let now = session.snapshot().unwrap();
        let mut changes = held.update(now);
        if let Some(moves) = changes.as_object_mut().unwrap().shift_remove("moves") {
            let number = |v: &Value| v.as_f64().unwrap();
            let moves: Vec<_> =
                moves.as_array().unwrap().iter().map(|m| (number(&m["at"]), number(&m["delta"]))).collect();
            for page in changes["pages"].as_array_mut().unwrap() {
                all += 1;
                if let Some(index) = page.as_u64() {
                    kept += 1;
                    *page = tree["pages"][index as usize].take();
                    shift(page, &moves, false);
                }
            }
        }
        tree = changes;
        if let Some(found) = differs(&tree, &now.document_tree(), String::new()) {
            println!("{key} edit {n} in {told}: {found}");
            tree = now.document_tree();
        }
        let fresh = engine.compose(now.document()).unwrap();
        if let Some(found) = differs(&tree, &fresh.document_tree(), String::new()) {
            println!("{key} edit {n} in {told}: not as new {found}");
        }
        let found = |book: &postext_engine::Snapshot| {
            book.findings().into_iter().map(|f| (f.chapter, f.details)).collect::<Vec<_>>()
        };
        if found(now) != found(&fresh) {
            println!("{key} edit {n} in {told}: other findings than new");
        }
    }
    println!("{key} kept {kept} of {all}");
}

/// The music drawn into a case by `migration/tree/scores.mjs`.
fn engravings(case: &Value) -> Vec<Engraving> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let system = |s: &Value| EngravedSystem {
        width: s["width"].as_f64().unwrap(),
        height: s["height"].as_f64().unwrap(),
        svg: s["svg"].as_str().unwrap().into(),
    };
    let drawn = |v: &Value| Engraving {
        format: v["format"].as_str().unwrap().into(),
        source: v["source"].as_str().unwrap().into(),
        width: v["width"].as_f64().unwrap(),
        staff_size: v["staffSize"].as_f64().unwrap(),
        systems: list(&v["systems"]).iter().map(system).collect(),
        title: v["title"].as_str().map(Into::into),
        composer: v["composer"].as_str().map(Into::into),
    };
    list(&case["engravings"]).iter().map(drawn).collect()
}

/// A picture of one white point.
const POINT: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\0\0\0\0:~\x9bU\0\0\0\nIDATx\x9cc\xf8\x0f\0\x01\
    \x01\x01\0\xb18\xf6\x14\0\0\0\0IEND\xaeB`\x82";

/// The document of a case.
fn document(case: &Value, printed: bool) -> postext_engine::Result<postext_engine::Document> {
    let locale = case["locale"].as_str().or_else(|| case["config"]["locale"].as_str()).unwrap_or("en");
    let resources = case.get("resources").cloned().unwrap_or(json!([]));
    let one = json!([{"file":"rules.md","title":"Rules","markdown":case["markdown"]}]);
    let parts = case.get("chapters").unwrap_or(&one).as_array().unwrap();
    let word = |c: &Value, key: &str| c[key].as_str().unwrap_or_default().to_owned();
    let listed: Vec<_> = parts.iter().map(|c| json!({"file":word(c, "file"),"title":word(c, "title")})).collect();
    let mut manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
        "chapters":listed,"config":case["config"],"resources":resources});
    if let Some(start) = case.get("start") {
        manifest["start"] = start.clone();
    }
    let chapter = |c: &Value| Chapter::new(word(c, "file"), word(c, "title"), word(c, "markdown"));
    let pictures = manifest["resources"].as_array().unwrap().iter().filter(|_| printed);
    let files = pictures.filter_map(|r| r["bitmap"]["fileId"].as_str()).map(|id| (id.to_owned(), POINT.into()));
    let files = files.collect();
    let doc = OpenOptions::default().from_parts(manifest, parts.iter().map(chapter).collect(), files);
    doc.map(|doc| doc.with_engravings(engravings(case)))
}

#[cfg(feature = "pdf")]
fn print(book: postext_engine::Snapshot) -> postext_engine::Result<Vec<u8>> {
    use postext_engine::{ExportOptions, Format};
    book.export_with(Format::Pdf, &ExportOptions::default(), &Default::default(), |_| ()).map(|file| file.bytes)
}

#[cfg(not(feature = "pdf"))]
fn print(_: postext_engine::Snapshot) -> postext_engine::Result<Vec<u8>> {
    panic!("build this example with the feature `pdf`");
}

fn main() {
    let mut args: Vec<_> = std::env::args().collect();
    let [scores, findings, pdf] = ["--scores", "--findings", "--pdf"].map(|name| args.iter().any(|a| a == name));
    let frames = args.iter().any(|a| a == "--check-frames");
    args.retain(|a| !a.starts_with("--"));
    let input = std::fs::read_to_string(&args[1]).unwrap();
    let published = args[1].ends_with(".jsonl");
    let cases: Vec<Value> = if published {
        input.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    } else {
        serde_json::from_value(serde_json::from_str::<Value>(&input).unwrap()["cases"].take()).unwrap()
    };
    let trees = if pdf { "/dev/null" } else { &args[2] };
    let mut out = BufWriter::new(std::fs::File::create(trees).unwrap());
    let engine = if published { library() } else { engine() };
    let chosen = |case: &&Value| args.get(3).is_none_or(|key| case["key"] == key.as_str());
    for (n, case) in cases.iter().enumerate().filter(|(_, case)| chosen(case)) {
        let doc = document(case, pdf);
        if let Ok(count) = std::env::var("EDITS") {
            if let Ok(doc) = doc {
                edits(&engine, case, doc, count.parse().unwrap(), frames);
            }
            continue;
        }
        let book = doc.and_then(|doc| engine.compose(&doc));
        if frames && let Ok(view) = &book {
            check_frames(case["key"].as_str().unwrap(), view);
        }
        if pdf {
            match book.and_then(print) {
                Ok(bytes) => std::fs::write(format!("{}/{n}.pdf", args[2]), bytes).unwrap(),
                Err(e) => eprintln!("{}: {e}", case["key"]),
            }
            continue;
        }
        if scores {
            let wanted = book.map(|book| book.score_requests()).unwrap_or_default();
            let wanted: Vec<_> = wanted
                .iter()
                .map(|r| {
                    json!({"format":&*r.format,"source":&*r.source,"width":r.width,"staffSize":r.staff_size,
                        "musicFont":&*r.music_font,"textFont":&*r.text_font,"spacing":r.spacing,
                        "barNumbers":&*r.bar_numbers})
                })
                .collect();
            writeln!(out, "{}", json!({"key":case["key"],"scores":wanted})).unwrap();
            continue;
        }
        if findings {
            let list = book.map(|book| {
                let rows = book.findings().into_iter().map(|f| {
                    let mut row = f.details;
                    if let Some(chapter) = f.chapter {
                        row["chapter"] = chapter.into();
                    }
                    row
                });
                rows.collect::<Vec<_>>()
            });
            let error = list.as_ref().err().map(|e| e.to_string());
            writeln!(out, "{}", json!({"key":case["key"],"findings":list.ok(),"error":error})).unwrap();
            continue;
        }
        let tree = book.map(|book| book.document_tree());
        let line = match tree {
            Ok(tree) => json!({"key":case["key"],"tree":tree}),
            Err(e) => json!({"key":case["key"],"tree":null,"error":e.to_string()}),
        };
        writeln!(out, "{line}").unwrap();
    }
}
