//! Cost of column balancing on a structured book: the first composition,
//! the parts of a pass that repeat, and a letter changed in one paragraph.
//! Arguments: approximate pages, samples and `single` or `double` columns.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, Document, Edit, Engine, FontDescriptor, Result};
use serde_json::json;
use std::{fmt::Write, time::Instant};

fn source(sections: usize) -> String {
    let mut s = String::from("# The survey\n\n");
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    for i in 0..sections {
        let _ = write!(s, "## Section {i} of the survey\n\n");
        for p in 0..4 {
            let _ = write!(s, "Place {i} {p} marks {}\n\n", words.repeat(2 + (i * 5 + p * 3) % 5));
        }
        let _ = write!(s, "### Findings\n\n- first point about {words}\n- second point\n- third point\n\n");
        let _ = write!(s, "Closing {i} {}\n\n", words.repeat(1 + i % 4));
    }
    s
}

fn line(name: &str, mut t: Vec<f64>, calls: u64) {
    t.sort_unstable_by(f64::total_cmp);
    let q = |p: usize| t[((t.len() - 1) * p).div_ceil(100)];
    println!(
        "{}",
        json!({"stage":name,"n":t.len(),"unit":"ms","p50":q(50),"p95":q(95),"p99":q(99),"allocations":calls})
    );
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let (pages, n) = (args[1].parse::<usize>().unwrap(), args[2].parse::<usize>().unwrap());
    let mut engine = Engine::new();
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
    engine.register_font("EB Garamond", std::fs::read(format!("{fonts}EBGaramond-400.ttf")).unwrap())?;
    engine.register_font(
        FontDescriptor::new("Open Sans").style(600, false),
        std::fs::read(format!("{fonts}OpenSans-600.ttf")).unwrap(),
    )?;
    let src = source(pages * 4 / 5);
    let kind = args.get(3).map_or("double", String::as_str);
    let doc = Document::book(
        "Survey",
        "en",
        vec![Chapter::new("x.md", "", src.as_str())],
        json!({"layout":{"layoutType":kind}}),
    )?;
    let (mut full, mut edits, mut calls) = (vec![], vec![], (0, 0));
    for _ in 0..n.min(9) {
        let before = allocations::totals().0;
        let now = Instant::now();
        std::hint::black_box(engine.compose(&doc)?);
        full.push(now.elapsed().as_secs_f64() * 1e3);
        calls.0 = allocations::totals().0 - before;
    }
    let mut session = engine.session(doc)?;
    let mut view = session.compose()?;
    let at = src.match_indices("fine sand").nth(src.matches("fine sand").count() / 2).unwrap().0;
    for i in 0..n {
        let text = if i % 2 == 0 { "best" } else { "fine" };
        let edit = Edit::new(&view, 0, at..at + 4, text);
        let before = allocations::totals().0;
        let now = Instant::now();
        view = session.edit(edit)?.snapshot;
        edits.push(now.elapsed().as_secs_f64() * 1e3);
        calls.1 = allocations::totals().0 - before;
    }
    println!("{}", json!({"pages":view.page_count(),"columns":kind,"passes":view.statistics().passes}));
    line("compose", full, calls.0);
    line("edit", edits, calls.1);
    let clean = engine.compose(view.document())?;
    assert!(clean.pages().eq(view.pages()), "an edited book must equal a clean composition");
    Ok(())
}
