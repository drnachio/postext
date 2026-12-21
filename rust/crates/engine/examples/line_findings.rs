//! Measure producing, querying and materializing independent per-page
//! warnings. Use one process per edition size. No file generation.
pub mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Chapter, Document, Edit, Engine, Result};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn book(text: &str, config: &Value) -> Result<Document> {
    Document::book("Rivers", "en", vec![Chapter::new("one.md", "", text)], config.clone())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let n: usize = std::env::args().nth(1).unwrap().parse()?;
    let rounds: usize = std::env::args().nth(2).unwrap_or_else(|| "101".to_string()).parse()?;
    assert!(n > 0 && rounds > 0);
    let row: Value = serde_json::from_str(&io::stdin().lock().lines().next().unwrap()?)?;
    assert_eq!(row["key"], "plain-line-60");
    let config = &row["config"];
    let phrase = row["markdown"].as_str().unwrap();
    let sep = "\n\n:::pagebreak\n\n";
    let before = std::iter::repeat_n(phrase, n).collect::<Vec<_>>().join(sep);
    let mut after = before.clone();
    let at = (n / 2) * (phrase.len() + sep.len());
    let (a, b) = ("echo", "echoing");
    assert_eq!(&after[at..at + a.len()], a);
    after.replace_range(at..at + a.len(), b);
    let e = Engine::with_fonts(support::fonts()?);
    let mut time = timings::Recorder::default();
    let mut s = e.session(book(&before, config)?)?;
    let mut prev = time.time("compose", || s.compose())?;
    let mut counts = vec![];
    let mut work = vec![];
    let mut expected = vec![];
    for text in [&before, &after] {
        let v = e.compose(&book(text, config)?)?;
        assert_eq!(v.page_count(), n);
        assert!(v.statistics().converged);
        counts.push(v.diagnostic_count());
        assert!(v.diagnostics().iter().all(|d| d.code == "raggedLine"), "{:?}", v.diagnostic(0));
        expected.push(v);
    }
    for i in 0..rounds + 6 {
        let (from, to, target) = if i % 2 == 0 { (a, b, &expected[1]) } else { (b, a, &expected[0]) };
        let edit = Edit::new(&prev, 0, at..at + from.len(), to);
        let mut warm = timings::Recorder::default();
        let meter = if i >= 6 { &mut time } else { &mut warm };
        let update = meter.time("edit", || s.edit(edit))?;
        let v = update.snapshot;
        let len = meter.time("count", || v.diagnostic_count());
        let index = len.saturating_sub(1);
        let last = meter.time("last", || v.diagnostic(index));
        let full = meter.time("all", || v.diagnostics());
        assert_eq!(last.as_ref(), full.get(index));
        assert_eq!(len, full.len());
        assert_eq!(full, target.diagnostics());
        assert!(v.pages().eq(target.pages()));
        if i >= 6 {
            let stats = v.statistics();
            work.push([update.damage.len(), stats.measured, stats.composed_pages, stats.reused_pages]);
        }
        prev = v;
    }
    println!(
        "{}",
        json!({"pages":n,"rounds":rounds,"counts":counts,"work":work,"times":time.samples,"requests":time.requests,"bytes":time.bytes})
    );
    Ok(())
}
