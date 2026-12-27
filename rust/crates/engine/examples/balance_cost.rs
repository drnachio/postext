//! Cost of column balancing on a structured book: the first composition,
//! the parts of a pass that repeat, and a letter changed in one paragraph.
//! Arguments: approximate pages, samples, `single` or `double` columns, and
//! `letters` to change letters all over the book instead of one word whose
//! paragraph ends in a space, which only a pass of the chapter can read, or
//! `lines` to write a sentence and take it out again. With `cap` after them
//! each section opens with a drop cap of three lines.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, Document, Edit, Engine, FontDescriptor, Result};
use serde_json::json;
use std::{fmt::Write, time::Instant};

fn source(sections: usize, tidy: bool) -> String {
    let mut s = String::from("# The survey\n\n");
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    let set = |n: usize| {
        let text = words.repeat(n);
        if tidy { text.trim_end().to_owned() } else { text }
    };
    for i in 0..sections {
        let _ = write!(s, "## Section {i} of the survey\n\n");
        for p in 0..4 {
            let _ = write!(s, "Place {i} {p} marks {}\n\n", set(2 + (i * 5 + p * 3) % 5));
        }
        let _ = write!(s, "### Findings\n\n- first point about {words}\n- second point\n- third point\n\n");
        let _ = write!(s, "Closing {i} {}\n\n", set(1 + i % 4));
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
    let src = source(pages * 4 / 5, args.get(4).is_some());
    let kind = args.get(3).map_or("double", String::as_str);
    let mut config = json!({"layout":{"layoutType":kind}});
    if args.get(5).is_some_and(|a| a == "cap") {
        config["headings"] = json!({"levels":[{"level":2,"dropCap":{"lines":3}}]});
    }
    let doc = Document::book("Survey", "en", vec![Chapter::new("x.md", "", src.as_str())], config)?;
    let (mut full, mut edits, mut calls) = (vec![], vec![], (0, 0));
    for _ in 0..n.min(200) {
        let before = allocations::totals().0;
        let now = Instant::now();
        std::hint::black_box(engine.compose(&doc)?);
        full.push(now.elapsed().as_secs_f64() * 1e3);
        calls.0 = allocations::totals().0 - before;
    }
    let mut session = engine.session(doc)?;
    let mut view = session.compose()?;
    let at = src.match_indices("fine sand").nth(src.matches("fine sand").count() / 2).unwrap().0;
    let letters: Vec<_> = src.match_indices("fine sand").map(|m| m.0).collect();
    let mut changed = false;
    let mut local = 0;
    for i in 0..n {
        let mode = args.get(4).map(String::as_str);
        let sentence = "and grain by grain leaves it where the slow water turns below the last of the old mills, ";
        if mode == Some("lines") {
            changed = !changed;
            let at = letters[(i / 2 * 7919) % letters.len()];
            let (bytes, text) = if changed { (at..at, sentence) } else { (at..at + sentence.len(), "") };
            let edit = Edit::new(&view, 0, bytes, text);
            let before = allocations::totals().0;
            let now = Instant::now();
            let update = session.edit(edit)?;
            view = update.snapshot;
            edits.push(now.elapsed().as_secs_f64() * 1e3);
            local += usize::from(update.reflow != postext_engine::Reflow::Publication);
            calls.1 = allocations::totals().0 - before;
            continue;
        }
        let (at, text) = if mode.is_some() {
            // Each place is written and put back, so that offsets hold.
            changed = !changed;
            (letters[(i / 2 * 7919) % letters.len()], if changed { "best" } else { "fine" })
        } else {
            (at, if i % 2 == 0 { "best" } else { "fine" })
        };
        let edit = Edit::new(&view, 0, at..at + 4, text);
        let before = allocations::totals().0;
        let now = Instant::now();
        let update = session.edit(edit)?;
        view = update.snapshot;
        edits.push(now.elapsed().as_secs_f64() * 1e3);
        local += usize::from(update.reflow != postext_engine::Reflow::Publication);
        calls.1 = allocations::totals().0 - before;
    }
    println!("{}", json!({"pages":view.page_count(),"columns":kind,"passes":view.statistics().passes,"local":local}));
    line("compose", full, calls.0);
    line("edit", edits, calls.1);
    let clean = engine.compose(view.document())?;
    assert!(clean.pages().eq(view.pages()), "an edited book must equal a clean composition");
    Ok(())
}
