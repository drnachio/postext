//! Where 1.x puts the blocks of small books: spaces, titles, parts and
//! floating boxes in columns that are filled and cut level. The places in
//! `even_columns/cases.json` were written by 1.x. Where 1.x is at fault,
//! `fault` says how, and `own` has the places that stand instead. A book
//! with `heights` compares also the heights of its columns, where a cut shows
//! that moves no line.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions};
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
    engine
}

type Row = (f64, f64, String);

fn row(place: &Value, text: &str) -> Row {
    let at = |field: &str| place[field].as_f64().unwrap();
    (at("x"), at("y"), text.trim().chars().take(10).collect())
}

/// The lines of a page, and what it shows without any.
fn rows(page: &Value) -> Vec<Row> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let reasons = ["blankForParity", "blankForForce"].into_iter().filter(|k| page[k] == true);
    let blank: Vec<Row> = reasons.map(|k| (0., 0., k.into())).collect();
    let mut out = vec![];
    let columns = list(&page["columns"]);
    for block in columns.iter().flat_map(|c| list(&c["blocks"])).chain(list(&page["floats"])) {
        let kind = block["type"].as_str().unwrap();
        let written = |l: &Value| l["text"].as_str().is_some_and(|t| !t.trim().is_empty());
        let lines: Vec<_> = list(&block["lines"]).into_iter().filter(written).collect();
        if (lines.is_empty() || kind == "resource") && block["bbox"]["height"].as_f64().unwrap() > 0.05 {
            out.push(row(&block["bbox"], block["resourceId"].as_str().unwrap_or(kind)));
        }
        out.extend(lines.iter().map(|l| row(&l["bbox"], l["text"].as_str().unwrap())));
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    blank.into_iter().chain(out).collect()
}

fn book_of(case: &Value) -> postext_engine::Document {
    let files: Vec<_> = case["chapters"].as_array().unwrap().iter().enumerate().collect();
    let listed: Vec<_> = files.iter().map(|(n, _)| json!({"file":format!("{n}.md"),"title":"T"})).collect();
    let manifest = json!({"id":"even","name":"Even","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":listed,"config":case["config"],"resources":case["resources"]});
    let chapters = files.iter().map(|(n, text)| Chapter::new(format!("{n}.md"), "T", text.as_str().unwrap()));
    OpenOptions::default().from_parts(manifest, chapters.collect(), Default::default()).unwrap()
}

#[test]
fn small_books_have_their_lines_where_1x_sets_them() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("even_columns/cases.json")).unwrap();
    let engine = engine();
    let mut wrong = vec![];
    for case in &cases {
        let book = book_of(case);
        let tree = engine.compose(&book).unwrap().document_tree();
        let now: Vec<Vec<Row>> = tree["pages"].as_array().unwrap().iter().map(rows).collect();
        let read = |field: &str| -> Vec<Vec<Row>> { serde_json::from_value(case[field].clone()).unwrap() };
        let faulty = case["fault"].is_string();
        let near = |a: &Row, b: &Row| (a.0 - b.0).abs() < 0.6 && (a.1 - b.1).abs() < 0.6 && a.2 == b.2;
        let same = |(a, b): (&Vec<Row>, &Vec<Row>)| {
            // Two rows of one height can come in either order.
            a.len() == b.len() && a.iter().all(|a| b.iter().any(|b| near(a, b)))
        };
        let alike = |known: &[Vec<Row>]| now.len() == known.len() && known.iter().zip(&now).all(same);
        let known = read("pages");
        let cut = |page: &Value| -> Vec<f64> {
            page["columns"].as_array().unwrap().iter().map(|c| c["bbox"]["height"].as_f64().unwrap()).collect()
        };
        let heights: Vec<Vec<f64>> = tree["pages"].as_array().unwrap().iter().map(cut).collect();
        let level = case["heights"].as_array().is_none_or(|given| {
            let given: Vec<Vec<f64>> = given.iter().map(|p| serde_json::from_value(p.clone()).unwrap()).collect();
            let near = |(a, b): (&Vec<f64>, &Vec<f64>)| {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.6)
            };
            given.len() == heights.len() && given.iter().zip(&heights).all(near)
        });
        if !level {
            wrong.push(format!("{}\n1.x {}\nnow {heights:?}", case["name"].as_str().unwrap(), case["heights"]));
        }
        if alike(&known) == faulty || faulty && !alike(&read("own")) {
            wrong.push(format!("{}\n1.x {known:?}\nnow {now:?}", case["name"].as_str().unwrap()));
        }
    }
    assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), cases.len(), wrong.join("\n\n"));
}

#[test]
fn rejection_on_an_earlier_page_leaves_the_next_chapters_line_breaks_alone() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("even_columns/cases.json")).unwrap();
    let mut case =
        cases.into_iter().find(|c| c["name"] == "a title offers its floating box the foot of the page again").unwrap();
    case["config"]["headings"]["balancing"] = json!({
        "fillShortColumns":true,"maxLinesBeforeLoose":1,"maxLooseParagraphs":4,
        "trackParagraphs":true,"maxTracking":24,"trailing":true,"trailingStep":"lines","beforeSpan":true
    });
    case["config"]["bodyText"] = json!({"optimalLineBreaking":true});
    let text = "The river rises in the hills and runs for many miles through a dry valley \
        before it meets the sea at a wide mouth where boats wait for the evening tide";
    let prose = |n| text.split_whitespace().cycle().take(n).collect::<Vec<_>>().join(" ") + ".";
    let second = format!("## The shore\n\n{}\n\n{}\n\n{}\n\n## The shore", prose(70), prose(35), prose(97));
    case["chapters"].as_array_mut().unwrap().push(json!(second));

    // The title and floating box briefly spill onto page two. The trial
    // fails and both chapters start on the same pages as in the control.
    let engine = engine();
    let compose = |c: &Value| {
        let v = engine.compose(&book_of(c)).unwrap();
        assert_eq!(v.page_count(), 3);
        let page = v.page(1).unwrap();
        assert!(page.fragments.iter().all(|f| f.block.chapter == 1));
        page.fragments
            .iter()
            .map(|f| f.lines.iter().map(|l| l.text().to_string()).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let trial = compose(&case);
    case["chapters"][0] = json!("The river.");
    let control = compose(&case);
    assert_eq!(control.last().unwrap().len(), 13);
    assert_eq!(trial, control);
}
