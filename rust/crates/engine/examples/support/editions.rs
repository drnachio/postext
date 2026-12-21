//! Time a round trip through document edits. Include work counters,
//! then verify the visible result of each edit outside the timer.
use super::{open, timings::Recorder};
use postext_engine::{CancellationToken, Edit, Engine, Result, Snapshot};
use serde_json::{Value, json};
use std::time::Instant;

// The timed path never builds the JSON projection. Check it afterwards
// and compare both directions of the edit with independent compositions.
pub fn measure(
    engine: &Engine,
    row: &Value,
    view: &Snapshot,
    rounds: usize,
    change: (&str, &str),
    label: &'static str,
) -> Result<Value> {
    let source = row["markdown"].as_str().unwrap();
    let pos = source.find(change.0).ok_or(postext_engine::Error::InvalidPosition)?;
    let alternative = source.replacen(change.0, change.1, 1);
    let next = engine.compose(&open(row, &alternative)?)?;
    let mut session = engine.session(open(row, source)?)?;
    let mut previous = session.compose()?;
    let mut time = Recorder::default();
    let mut work = vec![];
    for i in 0..rounds + 5 {
        if i == 5 {
            time = Recorder::default()
        }
        let mut first = None;
        let document = time.time("open", || open(row, source))?;
        let actual = time.time("compose", || {
            let clock = Instant::now();
            engine.compose_with(&document, &CancellationToken::new(), |event| {
                if first.is_none() && event.page.is_some() {
                    first = Some(clock.elapsed().as_secs_f64() * 1000.);
                }
            })
        })?;
        if let Some(t) = first {
            time.samples.entry("first").or_default().push(t);
        }
        assert!(actual.pages().eq(view.pages()));
        assert_eq!(actual.diagnostics(), view.diagnostics());
        let (from, to, target) = if i % 2 == 0 { (change.0, change.1, &next) } else { (change.1, change.0, view) };
        let edit = Edit::new(&previous, 0, pos..pos + from.len(), to);
        let update = time.time(label, || session.edit(edit))?;
        assert!(update.snapshot.pages().eq(target.pages()));
        assert_eq!(update.snapshot.diagnostics(), target.diagnostics());
        if i >= 5 {
            let stats = update.snapshot.statistics();
            work.push([update.damage.len(), stats.measured, stats.composed_pages, stats.reused_pages]);
        }
        previous = update.snapshot;
    }
    Ok(json!({"times":time.samples,"requests":time.requests,"bytes":time.bytes,"work":work}))
}
