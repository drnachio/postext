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
//! `migration/tree/scores.mjs` draws into the cases.
use postext_engine::{
    CONFIG_VERSION, Chapter, Edit, Engine, EngravedSystem, Engraving, FontDescriptor, HeldTree, OpenOptions,
};
use serde_json::{Value, json};
use std::io::{BufWriter, Write};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

fn face(engine: &mut Engine, face: &Value, path: &str) {
    let descriptor = FontDescriptor::new(face["family"].as_str().unwrap())
        .style(face["weight"].as_u64().unwrap() as u16, face["style"] == "italic" || face["italic"] == true);
    engine.register_font(descriptor, std::fs::read(path).unwrap()).unwrap();
}

/// The faces of the published books.
fn library() -> Engine {
    let mut engine = Engine::new();
    let fonts = std::env::var("POSTEXT_NAMED_FONTS").expect("POSTEXT_NAMED_FONTS names the folder of the pinned faces");
    let list = |file: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}rust/migration/{file}")).unwrap()).unwrap()
    };
    let (named, public) = (list("composed/named-faces.json"), list("openers/public-faces.json"));
    let (recipes, comics) = (list("openers/recipe-faces.json"), list("openers/comic-faces.json"));
    let own: Vec<Value> = std::env::var("POSTEXT_BOOK_FACES")
        .map(|file| serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap())
        .unwrap_or_default();
    for item in &own {
        // A path is absolute, or from the root of the repository.
        let file = std::path::Path::new(ROOT).join(item["file"].as_str().unwrap());
        face(&mut engine, item, file.to_str().unwrap());
    }
    for item in [&named["faces"], &public, &recipes].into_iter().flat_map(|l| l.as_array().unwrap()) {
        if own.iter().any(|o| o["family"] == item["family"]) {
            continue;
        }
        let folder = if item["origin"] == "cli" { format!("{ROOT}packages/postext-cli/fonts") } else { fonts.clone() };
        face(&mut engine, item, &format!("{folder}/{}", item["file"].as_str().unwrap()));
    }
    for item in comics.as_array().unwrap() {
        face(&mut engine, item, &format!("{ROOT}{}", item["file"].as_str().unwrap()));
    }
    engine
}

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
/// and compare the tree brought up to date with the one written whole.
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

fn main() {
    let mut args: Vec<_> = std::env::args().collect();
    let scores = args.iter().any(|a| a == "--scores");
    args.retain(|a| a != "--scores");
    let input = std::fs::read_to_string(&args[1]).unwrap();
    let published = args[1].ends_with(".jsonl");
    let cases: Vec<Value> = if published {
        input.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    } else {
        serde_json::from_value(serde_json::from_str::<Value>(&input).unwrap()["cases"].take()).unwrap()
    };
    let mut out = BufWriter::new(std::fs::File::create(&args[2]).unwrap());
    let engine = if published { library() } else { engine() };
    let chosen = |case: &&Value| args.get(3).is_none_or(|key| case["key"] == key.as_str());
    for case in cases.iter().filter(chosen) {
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":resources});
        let chapter = Chapter::new("rules.md", "Rules", case["markdown"].as_str().unwrap());
        let doc = OpenOptions::default()
            .from_parts(manifest, vec![chapter], Default::default())
            .map(|doc| doc.with_engravings(engravings(case)));
        if let Ok(count) = std::env::var("EDITS") {
            if let Ok(doc) = doc {
                edits(&engine, case["key"].as_str().unwrap(), doc, count.parse().unwrap());
            }
            continue;
        }
        let book = doc.and_then(|doc| engine.compose(&doc));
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
        let tree = book.map(|book| book.document_tree());
        let line = match tree {
            Ok(tree) => json!({"key":case["key"],"tree":tree}),
            Err(e) => json!({"key":case["key"],"tree":null,"error":e.to_string()}),
        };
        writeln!(out, "{line}").unwrap();
    }
}
