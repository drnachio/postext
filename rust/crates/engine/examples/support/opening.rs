//! Controlled single-paragraph edits. Validate the entire revision
//! against an independently composed reference outside the timer.
use super::{Edit, Engine, Result, Value, json, open, timings::Recorder};

pub(super) fn edits(engine: &Engine, req: &Value, samples: usize) -> Result<Value> {
    let source = req["markdown"].as_str().unwrap();
    let mut replies = Vec::new();
    for (old, new) in [("H", "W"), ("sky", "horizon")] {
        let start = source.find(if old == "H" { "Half past" } else { old }).unwrap();
        let initial = open(req, source)?;
        let mut changed = source.to_string();
        changed.replace_range(start..start + old.len(), new);
        let reference = [engine.compose(&open(req, &changed)?)?, engine.compose(&initial)?];
        let mut session = engine.session(initial)?;
        let mut view = session.compose()?;
        let mut time = Recorder::default();
        let mut previewed = 0;
        let mut work = vec![];
        for i in 0..samples + 5 {
            if i == 5 {
                time = Recorder::default();
            }
            let (from, to) = if i % 2 == 0 { (old, new) } else { (new, old) };
            let edit = || Edit::new(&view, 0, start..start + from.len(), to);
            let preview = time.time("preview", || session.preview(edit()))?;
            let update = time.time("edit", || session.edit(edit()))?;
            let expected = &reference[i % 2];
            let after = update.snapshot;
            assert!(after.pages().eq(expected.pages()), "stale page at {} {i}", req["key"]);
            assert_eq!(after.diagnostics(), expected.diagnostics());
            if i >= 5 {
                previewed += usize::from(preview.is_some());
                let stats = after.statistics();
                work.push([stats.measured, stats.composed_pages, stats.reused_pages, update.damage.len()]);
            }
            view = after;
        }
        replies.push(json!({"from":old,"to":new,"times":time.samples,"bytes":time.bytes,
            "allocations":time.requests,"previews":previewed,"work":work}));
    }
    Ok(json!({"key":req["key"],"edits":replies}))
}
