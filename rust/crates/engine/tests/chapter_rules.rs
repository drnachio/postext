//! Reduced chapters whose places 1.x fixes. Each one isolates a rule that
//! the public books need: grid snapping at the end of a container, the
//! space given to a short column, the closing cut of a section and others.
//! `migration/openers/chapter-rules.mjs` writes the reference from 1.x.
#[path = "common/cut_places.rs"]
mod cut_places;
#[path = "../examples/support/placed.rs"]
mod placed;
use postext_engine::{
    CONFIG_VERSION, Chapter, Diagnostic, Engine, FontDescriptor, OpenOptions, Rect, Snapshot,
    vdt::{HeadingContent, Role},
};
use serde_json::{Value, json};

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
    let comics = include_str!("../../../migration/openers/comic-faces.json");
    for face in serde_json::from_str::<Vec<Value>>(comics).unwrap() {
        let text = |key: &str| face[key].as_str().unwrap();
        if !matches!(text("family"), "Bangers" | "Comic Neue") {
            // Another script would stand in for the letters of the text.
            continue;
        }
        let bytes = std::fs::read(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), text("file"))).unwrap();
        let weight = face["weight"].as_u64().unwrap() as u16;
        let descriptor = FontDescriptor::new(text("family")).style(weight, text("style") == "italic");
        engine.register_font(descriptor, bytes).unwrap();
    }
    engine
}

/// The first place where two results differ. Lengths may differ by the
/// rounding of the stored reference.
fn differs(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            ((x.as_f64()? - y.as_f64()?).abs() > 1e-3).then(|| format!("{path}: {x} is now {y}"))
        }
        (Value::Array(x), Value::Array(y)) => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (x, y))| differs(&format!("{path}/{i}"), x, y))
            .or_else(|| (x.len() != y.len()).then(|| format!("{path}: {a} is now {b}"))),
        (Value::Object(x), Value::Object(_)) => x.iter().find_map(|(k, x)| differs(&format!("{path}/{k}"), x, &b[k])),
        _ => (a != b).then(|| format!("{path}: {a} is now {b}")),
    }
}

/// Four controls keep the old mid-letter split in their capture. The
/// compound fits in the same two rows with a break at its hyphen (#2745).
fn written_hyphen(name: &str, expected: &mut Value) -> bool {
    let centered = match name {
        "wrapped title joined 120 None left" | "wrapped title joined 120 False left" => false,
        "wrapped title joined 120 None center" | "wrapped title joined 120 False center" => true,
        _ => return false,
    };
    let rows = &mut expected["slots"][0]["marks"][0]["lines"];
    assert_eq!(rows[1][0], "twenty-on");
    assert_eq!(rows[2][0], "e-year");
    for (i, text, width) in [(1, "twenty-", 87.54), (2, "one-year", 96.69)] {
        rows[i][0] = json!(text);
        rows[i][3] = json!(width);
        if centered {
            rows[i][1] = json!((120. - width) / 2.);
        }
    }
    true
}

/// The allocation after the final cut differs from 1.x in four cases
/// (#2750). No line may move to another page, column or box. In
/// particular the code at the head of the second column in "the cut
/// of a closing band after balanced text" must still stay whole.
fn balanced(name: &str, expected: &mut Value) -> bool {
    let (rows, change, surface) = match name {
        "#2680 two closing boxes follow each other down" => {
            // The unspent line goes to the paragraph after the formula.
            // Both columns now reach the same grid line.
            assert_eq!(expected["columns"][0][3], 660);
            assert_eq!(expected["columns"][1][3], 640);
            expected["columns"][1][3] = 660.into();
            (40..47, 20., None)
        }
        // A box that no longer closes its column gives back the extra
        // space above it. Move just the box and its own lines.
        "#2680 the last page of a box alone" => (24..27, -8.5, Some(0)),
        "balance-box-closes-its-column" => (27..34, -88. / 15., Some(0)),
        "#2680 list spacing under code 184" => (13..15, -8.5, Some(1)),
        _ => return false,
    };
    let shift = |v: &mut Value| *v = json!(v.as_f64().unwrap() + change);
    if let Some(i) = surface {
        assert_eq!(expected["surfaces"][i][1], "box");
        assert_eq!(expected["drawn"][i][1], "box");
        shift(&mut expected["surfaces"][i][4]);
        shift(&mut expected["drawn"][i][2]["y"]);
    }
    for i in rows {
        let line = &mut expected["body"][i];
        assert_eq!(line[1], 1);
        shift(&mut line[3]["frame"]["y"]);
        shift(&mut line[3]["baseline"]);
    }
    true
}

/// Four older projections interpret a double backtick as two separate
/// delimiters (#2743, decision 563). Keep all their other lines, source
/// intervals, page numbers and measurements under the original check.
fn literal_code(name: &str, expected: &mut Value) -> bool {
    match name {
        "lists-scope-chapter" | "lists-scope-book" | "lists-scope-none" => {
            let line = &mut expected["body"][2][3];
            let intro = if name == "lists-scope-chapter" { "active radiation (PAR)" } else { "PAR" };
            assert_eq!(line["text"], format!("{intro} more ::gls{{par}} :gls{{par}} `a:gls{{par}}`` PAR x"));
            line["text"] = format!("{intro} more ::gls{{par}} :gls{{par}} a`:gls{{par}} PAR x").into();
            // The one backtick inside the code replaces three printed ticks.
            line["frame"]["width"] = if name == "lists-scope-chapter" { json!(818.7) } else { json!(596.6) };
        }
        "index-marks-in-code-spans" => {
            let body = expected["body"].as_array_mut().unwrap();
            assert_eq!(body.len(), 3);
            assert_eq!(body[0][3]["text"], "a `x:index{term=q} b yz` c");
            assert_eq!(body[1][3]["text"], "R");
            assert_eq!(body[2][3]["text"], "r, 1");
            // Both markers are literal, so neither generates an index entry.
            body.truncate(1);
            body[0][3]["text"] = "a x:index{term=q} b y`:index{term=r}`z c".into();
            body[0][3]["frame"]["width"] = json!(518.4667);
            expected["columns"][0][3] = json!(50);
        }
        _ => return false,
    }
    true
}

/// 1.x gives the paragraphs it makes for an exercise the offset of the
/// opening fence, or counts printed characters from there. This engine
/// keeps the authored offsets. Either has to stay in the same exercise.
fn settle_exercise_sources(markdown: &str, old: &mut Value, new: &Value) {
    let mut exercises = vec![];
    let (mut at, mut open) = (0, None::<(usize, usize)>);
    for line in markdown.split_inclusive('\n') {
        let colons = line.len() - line.trim_start_matches(':').len();
        let end = at + line.encode_utf16().count();
        match open {
            None if colons >= 3 && line[colons..].starts_with("exercise") => open = Some((colons, at)),
            // A nested fence of the same length closes first.
            Some((n, start)) if colons == n && line[colons..].trim().is_empty() => {
                exercises.push(start..end);
                open = None;
            }
            _ => (),
        }
        at = end;
    }
    let (Some(old), Some(new)) = (old["body"].as_array_mut(), new["body"].as_array()) else { return };
    for (a, b) in old.iter_mut().zip(new) {
        for i in 0..2 {
            let (Some(x), Some(y)) = (a[3]["source"][i].as_u64(), b[3]["source"][i].as_u64()) else { continue };
            if exercises.iter().any(|e| [x, y].iter().all(|&v| e.start <= v as usize && v as usize <= e.end)) {
                a[3]["source"][i] = y.into();
            }
        }
    }
}

#[test]
fn reduced_chapters_keep_the_places_of_the_original_engine() {
    // `POSTEXT_RULES` names another file of cases, to try before they are kept.
    let stored = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migration/openers/chapter-rules.json");
    let file = std::env::var("POSTEXT_RULES").unwrap_or_else(|_| stored.into());
    let data: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let cases = data["cases"].as_array().unwrap();
    // The cases do not depend on one another. Each part has its own engine.
    let part = cases.len().div_ceil(4);
    let failed: Vec<String> = std::thread::scope(|threads| {
        let parts = cases.chunks(part).map(|part| threads.spawn(|| compare(part))).collect::<Vec<_>>();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "{} of {}:\n{}", failed.len(), cases.len(), failed.join("\n"));
}

/// The pins that were missed and the pictures that were cropped, as the
/// content findings of 1.x tell them.
fn float_findings(book: &Snapshot) -> Vec<Value> {
    let told = |d: &&Diagnostic| matches!(d.code, "floatPinMissed" | "floatCropped");
    let row = |d: &Diagnostic| {
        let mut v = d.details.as_deref().cloned().unwrap_or_default();
        v.insert("kind".into(), d.code.into());
        v.insert("page".into(), json!(d.page));
        if let Some(r) = &d.source {
            v.insert("source".into(), json!([r.start.utf16, r.end.utf16]));
        }
        Value::Object(v)
    };
    book.diagnostics().iter().filter(told).map(row).collect()
}

/// The titles with a design in the frames of composed pages, on the axes of
/// their frame, with the elements in the order of their ids.
fn frame_titles(book: &Snapshot) -> Vec<Value> {
    let rect = |r: Rect| json!([r.x, r.y, r.width, r.height]);
    let mut rows = vec![];
    for page in book.pages() {
        for frame in page.composed.iter().flat_map(|c| c.frames.iter()) {
            let axes = frame.exchange_content_on(&book.styles().page, page.trim);
            for i in frame.fragments.clone() {
                let Some(band) = page.heading_band(i) else { continue };
                let lines = &page.fragments[i].lines;
                let mut elements: Vec<_> = band
                    .elements
                    .iter()
                    .filter_map(|e| {
                        let words: Vec<_> = match &e.content {
                            HeadingContent::Text { lines: own, .. } => lines[own.clone()].iter().collect(),
                            HeadingContent::Box(_) | HeadingContent::Rule(_) | HeadingContent::Image(_) => vec![],
                            _ => return None,
                        };
                        let words: Vec<_> = words.iter().map(|l| l.text()).collect();
                        Some((e.id.clone(), json!([*e.id, rect(axes.bounds(e.bounds)), words])))
                    })
                    .collect();
                elements.sort_by(|a, b| a.0.cmp(&b.0));
                let elements: Vec<_> = elements.into_iter().map(|e| e.1).collect();
                rows.push(json!([page.index, *frame.name, frame.scale, rect(axes.bounds(band.bounds)), elements]));
            }
        }
    }
    rows
}

/// The titles, boxes and tables printed over a hole of their page. The
/// lines of the text follow the shape of the hole, not its bounds.
fn over_holes(book: &Snapshot) -> usize {
    let mut found = 0;
    for page in book.pages() {
        let Some(die) = &page.die_cut else { continue };
        let crosses = |r: Rect| {
            die.holes
                .iter()
                .map(|h| h.bounds)
                .any(|h| r.x < h.right() - 1. && r.right() > h.x + 1. && r.y < h.bottom() - 1. && r.bottom() > h.y + 1.)
        };
        for f in page.fragments.iter() {
            let boxed = matches!(f.role, Role::Callout | Role::Table) && crosses(f.bounds);
            let title = matches!(f.role, Role::Heading(_));
            let words = |l: &&postext_engine::PlacedLine| title && !l.text().trim().is_empty() && crosses(l.bounds);
            found += usize::from(boxed) + f.lines.iter().filter(words).count();
        }
    }
    found
}

const UNEVEN_VERSE: &str = "uneven line numbers numbers poem start two";

/// In the 1.x capture a stanza carries its wide measure into a narrow
/// column. Sixteen rows cross the trim. Keep the capture as a control
/// and check the new breaks, sources and numbering independently (#2863).
fn check_verse(case: &Value, book: &Snapshot, placed: &Value) {
    let old = &case["placed"];
    let before = old["body"].as_array().unwrap();
    let after = placed["body"].as_array().unwrap();
    let outside = |row: &&Value| {
        let frame = &row[3]["frame"];
        frame["x"].as_f64().unwrap() + frame["width"].as_f64().unwrap() > 600.5
    };
    assert_eq!(before.iter().filter(outside).count(), 16);
    assert_eq!(after.iter().filter(outside).count(), 0);
    let text = |rows: &[Value]| rows.iter().map(|r| r[3]["text"].as_str().unwrap()).collect::<Vec<_>>().join(" ");
    assert_eq!(text(before), text(after));
    for (a, b) in before.iter().zip(after).take(14) {
        assert_eq!(differs("first column", a, b), None);
    }

    let source = case["markdown"].as_str().unwrap();
    assert!(source.is_ascii()); // Byte and UTF-16 offsets agree here.
    let starts = [0, 562, 717, 865, 1013, 1325, 1646, 1955, 2103, 2634, 2782, 3078];
    let counts = [14, 9, 10, 10, 14, 14, 12, 10, 13, 10, 8, 5];
    let mut at = 0;
    let mut end = 0;
    for (i, (start, count)) in starts.into_iter().zip(counts).enumerate() {
        let (p, c) = (i / 2, i % 2);
        assert_eq!(after[at][3]["source"][0], start);
        let mut y = 60;
        for row in &after[at..at + count] {
            assert_eq!(row[0], p);
            assert_eq!(row[1], c);
            assert_eq!(row[2], "paragraph");
            let line = &row[3];
            let from = line["source"][0].as_u64().unwrap() as usize;
            assert!(from >= end);
            end = line["source"][1].as_u64().unwrap() as usize;
            assert!(source[from..end].contains(line["text"].as_str().unwrap()));
            if matches!(from, 643 | 1807) {
                y += 24; // Space between stanzas.
            }
            assert_eq!(differs("row", &json!({"frame":{"y":y,"height":24},"baseline":y as f64 + 19.2}), line), None);
            y += 24;
        }
        // The last stanza break occupies the final row of the first column on page five.
        let depth = y - 60 + if end == 2632 { 24 } else { 0 };
        let mut column = json!([p, c, old["columns"][c][2], depth]);
        if p == 5 {
            column[2]["height"] = json!(192); // Last pair balances to the taller column.
        }
        assert_eq!(differs("column", &column, &placed["columns"][i]), None);
        at += count;
    }
    assert_eq!(at, after.len());
    assert_eq!(end, source.trim_end().len());
    assert_eq!(placed["columns"].as_array().unwrap().len(), 12);
    let mut pages = old["pages"].clone();
    pages.as_array_mut().unwrap().push(json!([5, "6", false]));
    assert_eq!(placed["pages"], pages);
    let mut numbers = vec![];
    for page in book.pages() {
        for line in page.fragments.iter().flat_map(|f| f.lines.iter()) {
            let ink = line.paint_bounds();
            assert!(ink.x >= page.trim.x - 0.5 && ink.right() <= page.trim.right() + 0.5);
        }
        for mark in page.line_number_marks.iter() {
            let fragment = &page.fragments[mark.fragment];
            assert_eq!(mark.column, fragment.column);
            assert!(fragment.lines[mark.line].text().starts_with("The "));
            numbers.push(mark.number);
        }
    }
    assert_eq!(numbers, [12, 14, 16, 18, 20, 22, 24, 3, 6, 9, 12]);
}

fn compare(cases: &[Value]) -> Vec<String> {
    let engine = engine();
    let mut failed = vec![];
    for case in cases {
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let mut manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":resources});
        if let Some(start) = case.get("start") {
            manifest["start"] = start.clone();
        }
        let chapter = Chapter::new("rules.md", "Rules", case["markdown"].as_str().unwrap());
        let mut covered = 0;
        let mut cut = None;
        let placed = OpenOptions::default()
            .from_parts(manifest, vec![chapter], Default::default())
            .and_then(|doc| engine.compose(&doc))
            .map(|book| {
                let mut placed = placed::chapters(&book);
                if case["key"] == UNEVEN_VERSE {
                    check_verse(case, &book, &placed);
                }
                placed["titles"] = frame_titles(&book).into();
                covered = over_holes(&book);
                cut = cut_places::reviewed(case, &book);
                (placed, float_findings(&book))
            });
        // Some cases set Chinese in Latin faces. Only this engine says so.
        // 1.x lists these with its content findings, and the comparison of
        // the document trees has them. The stored list does not.
        let title = case["key"].as_str().unwrap().starts_with("wrapped title");
        let placed = placed.map(|(mut v, floats)| {
            let expected = case["findings"].as_array().cloned().unwrap_or_default();
            if let Some(d) = differs("/findings", &json!(expected), &json!(floats)) {
                failed.push(format!("{} {d}", case["key"]));
            }
            v["warnings"].as_array_mut().unwrap().retain(|code| match code.as_str().unwrap() {
                "missing-glyphs"
                | "raggedLine"
                | "glossaryUndefinedTerm"
                | "hyphenationFallback"
                | "floatShrunk"
                | "floatCropped"
                | "floatPinMissed"
                | "textWrap"
                | "afterText" => false,
                code => !(title && code.starts_with("wordDivided")),
            });
            // A notice 1.x never gives has to be declared, and has to appear.
            for code in case["nativeOnly"].as_array().into_iter().flatten() {
                let warnings = v["warnings"].as_array_mut().unwrap();
                match warnings.iter().position(|w| w == code) {
                    Some(at) => drop(warnings.remove(at)),
                    None => warnings.push(json!(format!("missing {code}"))),
                }
            }
            v
        });
        match placed {
            Ok(placed) => {
                // `POSTEXT_PLACED` prints what Rust places, to read beside it.
                if std::env::var_os("POSTEXT_PLACED").is_some() {
                    println!("PLACED {}", json!({"key": case["key"], "placed": &placed}));
                }
                let mut expected = case["placed"].clone();
                settle_exercise_sources(case["markdown"].as_str().unwrap(), &mut expected, &placed);
                // A place of our own has to be declared, and has to differ.
                for (at, own) in case["drawnElsewhere"]["rows"].as_object().into_iter().flatten() {
                    let row = &mut expected["drawn"][at.parse::<usize>().unwrap()];
                    if differs("", row, own).is_none() {
                        failed.push(format!("{} /drawn/{at} is where 1.x has it", case["key"]));
                    }
                    *row = own.clone();
                }
                let found = differs("", &expected, &placed);
                if case["key"] == UNEVEN_VERSE {
                    // check_verse covers the three fields affected by the new breaks.
                    for field in ["pages", "columns", "body"] {
                        expected.as_object_mut().unwrap().remove(field);
                    }
                    failed.extend(differs("", &expected, &placed).map(|d| format!("{} {d}", case["key"])));
                    continue;
                }
                if literal_code(case["key"].as_str().unwrap(), &mut expected) {
                    assert!(found.is_some(), "{} is back to the 1.x delimiters", case["key"]);
                    failed.extend(differs("", &expected, &placed).map(|d| format!("{} {d}", case["key"])));
                    continue;
                }
                if written_hyphen(case["key"].as_str().unwrap(), &mut expected) {
                    assert!(found.is_some(), "{} is back to a broken compound", case["key"]);
                    failed.extend(differs("", &expected, &placed).map(|d| format!("{} {d}", case["key"])));
                    continue;
                }
                if balanced(case["key"].as_str().unwrap(), &mut expected) {
                    assert!(found.is_some(), "{} is back to the 1.x spacing", case["key"]);
                    failed.extend(differs("", &expected, &placed).map(|d| format!("{} {d}", case["key"])));
                    continue;
                }
                if let Some(clear) = cut {
                    assert!(found.is_some(), "{} is back over its cut", case["key"]);
                    failed.extend(differs("", &clear, &placed).map(|d| format!("{} {d}", case["key"])));
                    continue;
                }
                // 1.x prints over a hole here. Ours has to differ, clear of it.
                if case["overHole"] == true {
                    if found.is_none() || covered > 0 {
                        failed.push(format!("{} has {covered} lines over a hole", case["key"]));
                    }
                    continue;
                }
                // What is wrong in 1.x is written with the case, and so is what
                // is right. The two have to differ.
                if let Some(fault) = case["fault"].as_str() {
                    if found.is_none() {
                        failed.push(format!("{} is as in 1.x: {fault}", case["key"]));
                    }
                    let own = differs("", &case["own"], &placed);
                    failed.extend(own.map(|d| format!("{} {d}, and not as stored", case["key"])));
                    continue;
                }
                failed.extend(found.map(|d| format!("{} {d}", case["key"])))
            }
            Err(e) => failed.push(format!("{} {e}", case["key"])),
        }
    }
    failed
}
