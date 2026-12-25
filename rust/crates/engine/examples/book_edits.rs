//! Cost of writing in a book of many chapters. A letter keeps the lines of
//! its paragraph in most places, and a sentence moves the text after it.
//! The other edits change a title, part a paragraph in two, and add enough
//! text for another sheet.
//! Arguments: approximate pages, chapters, samples, `single` or `double`, and
//! `contents` for a book that opens with a list of its titles.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, Document, Edit, Engine, FontDescriptor, Reflow, Result};
use serde_json::json;
use std::{fmt::Write, time::Instant};

fn source(chapter: usize, sections: usize) -> String {
    let mut s = format!("# Survey {chapter}\n\n");
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    let set = |n: usize| words.repeat(n).trim_end().to_owned();
    for i in 0..sections {
        let _ = write!(s, "## Section {i} of the survey\n\n");
        for p in 0..4 {
            let _ = write!(s, "Place {i} {p} marks {}.\n\n", set(2 + (i * 5 + p * 3 + chapter) % 5));
        }
        let _ = write!(s, "### Findings\n\n- first point about {}\n- second point\n- third point\n\n", set(1));
        let _ = write!(s, "Closing {i} {}.\n\n", set(1 + i % 4));
    }
    s
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let number = |i: usize| args[i].parse::<usize>().unwrap();
    let (pages, chapters, n) = (number(1), number(2), number(3));
    let kind = args.get(4).map_or("double", String::as_str);
    let mut engine = Engine::new();
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
    engine.register_font("EB Garamond", std::fs::read(format!("{fonts}EBGaramond-400.ttf")).unwrap())?;
    engine.register_font(
        FontDescriptor::new("Open Sans").style(600, false),
        std::fs::read(format!("{fonts}OpenSans-600.ttf")).unwrap(),
    )?;
    let mut sources: Vec<_> = (0..chapters).map(|c| source(c, (pages * 4 / 5 / chapters).max(1))).collect();
    if args.get(5).is_some_and(|a| a == "contents") {
        sources.insert(0, "# Contents\n\n:::toc{levels=2}\n:::\n".into());
    }
    let first = sources.len() - chapters;
    let parts = sources.iter().enumerate().map(|(i, s)| Chapter::new(format!("{i}.md"), "", s.as_str())).collect();
    let doc = Document::book("Survey", "en", parts, json!({"layout":{"layoutType":kind}}))?;
    let mut session = engine.session(doc)?;
    let now = Instant::now();
    let mut view = session.compose()?;
    println!(
        "{}",
        json!({"pages":view.page_count(),"chapters":chapters,"columns":kind,"compose":now.elapsed().as_secs_f64()*1e3})
    );
    for (name, old, new) in [
        ("letter", "fine sand", "fine sands"),
        (
            "sentence",
            "stand and",
            "stand, some of them empty since the winter when the bridge was lost to the water, and",
        ),
        ("title", "of the survey\n", "of the surveys\n"),
        ("parting", " fine sand", "\n\nfine sand"),
        ("sheet", " fine sand", &" fine sand".repeat(900)),
    ] {
        let (mut times, mut ways, mut calls) = (vec![], [0; 3], 0);
        for i in 0..n {
            let chapter = first + i * 7919 % chapters;
            let places: Vec<_> = sources[chapter].match_indices(old).map(|m| m.0).collect();
            let at = places[i * 104_729 % places.len()];
            // Each place is written and put back, so that offsets hold.
            for (from, to) in [(old, new), (new, old)] {
                let before = allocations::totals().0;
                let now = Instant::now();
                let update = session.edit(Edit::new(&view, chapter, at..at + from.len(), to))?;
                times.push(now.elapsed().as_secs_f64() * 1e3);
                calls += allocations::totals().0 - before;
                ways[match update.reflow {
                    Reflow::Paragraph => 0,
                    Reflow::Region => 1,
                    _ => 2,
                }] += 1;
                view = update.snapshot;
                if i == 0 {
                    let clean = engine.compose(view.document())?;
                    assert!(clean.pages().eq(view.pages()), "an edited book must equal a clean composition");
                }
            }
        }
        times.sort_unstable_by(f64::total_cmp);
        let q = |p: usize| times[((times.len() - 1) * p).div_ceil(100)];
        println!(
            "{}",
            json!({"edit":name,"n":times.len(),"unit":"ms","p50":q(50),"p95":q(95),"p99":q(99),
                "allocations":calls / times.len() as u64,"paragraph":ways[0],"region":ways[1],"publication":ways[2]})
        );
    }
    Ok(())
}
