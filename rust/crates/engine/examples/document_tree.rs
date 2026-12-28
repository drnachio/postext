//! Write the document tree of 1.x for each case of a file, one JSON line
//! each, in the faces of the command-line package.
//! `migration/tree/reference.mjs` writes the same file from 1.x, and
//! `migration/tree/compare.py` compares both. A third argument names the
//! only case to write.
//!
//! With `EDITS=n` each case is edited n times instead, and the tree that
//! [HeldTree] brings up to date is compared with the one written whole.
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

/// Edit each case `count` times at places that depend on its number only,
/// and compare the tree brought up to date with the one written whole, and
/// the edited pages and findings with those of a new composition.
fn edits(engine: &Engine, key: &str, doc: postext_engine::Document, count: usize) {
    let mut session = engine.session(doc).unwrap();
    let Ok(first) = session.compose() else { return };
    let mut held = HeldTree::new(&first);
    let mut tree = first.document_tree();
    let mut seed = key.bytes().fold(7u64, |n, b| n.wrapping_mul(31).wrapping_add(b.into()));
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % most.max(1)
    };
    let (mut kept, mut all) = (0, 0);
    for n in 0..count {
        let view = session.snapshot().unwrap().clone();
        let source = view.document().chapter(0).unwrap().source.clone();
        let text = source.slice(0..source.len().utf8).unwrap().into_owned();
        let mut at = next(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let gone = text[at..].chars().next().map_or(0, char::len_utf8);
        let (end, put) = match next(8) {
            0 => (at + gone, ""),
            1 => (at, " "),
            2 => (at, "\n\n"),
            3 => (at + gone, "z"),
            _ => (at, "e"),
        };
        match session.edit(Edit::new(&view, 0, at..end, put)) {
            Ok(update) => held.edited(&update),
            Err(_) => continue,
        }
        // Now and then the reader misses a state.
        if next(5) == 0 && n + 1 < count {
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
            println!("{key} edit {n} at {at}..{end} {put:?}: {found}");
            tree = now.document_tree();
        }
        let fresh = engine.compose(now.document()).unwrap();
        if let Some(found) = differs(&tree, &fresh.document_tree(), String::new()) {
            println!("{key} edit {n} at {at}..{end} {put:?}: not as new {found}");
        }
        let told = |book: &postext_engine::Snapshot| {
            book.findings().into_iter().map(|f| (f.chapter, f.details)).collect::<Vec<_>>()
        };
        if told(now) != told(&fresh) {
            println!("{key} edit {n} at {at}..{end} {put:?}: other findings than new");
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
                edits(&engine, case["key"].as_str().unwrap(), doc, count.parse().unwrap());
            }
            continue;
        }
        let book = doc.and_then(|doc| engine.compose(&doc));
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
