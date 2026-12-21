//! Exercise the fitted text and its dependants across two revisions.
use super::{Edit, Engine, Result, Value, json, open, timings::Recorder};
use postext_engine::{Affinity, Position, Snapshot, Target};

fn probe(doc: &Snapshot, pos: Position, clock: &mut Recorder) {
    let c = clock.time("caret", || doc.caret(pos, Affinity::Downstream)).unwrap();
    let page = c.line.location.page;
    let point = c.center();
    let hit = clock.time("hit", || doc.hit_test(page, point)).unwrap();
    let Target::Text(at) = hit.target else { panic!("expected a text hit") };
    assert_eq!(at.position(), pos);
    assert_eq!(doc.caret_at(page, point), Some(at));
}

pub(super) fn edits(engine: &Engine, row: &Value, samples: usize) -> Result<Value> {
    let original = row["markdown"].as_str().unwrap();
    let full = "Water moves between green stones and trees. Across the river lies the village.";
    let reduced = "Water moves.";
    let start = original.find(full).unwrap();
    let changed = original.replacen(full, reduced, 1);
    let initial = open(row, original)?;
    let references = [engine.compose(&open(row, &changed)?)?, engine.compose(&initial)?];
    let mut session = engine.session(initial)?;
    let mut view = session.compose()?;
    let mut clock = Recorder::default();
    let mut work = vec![];
    for i in 0..samples + 5 {
        if i == 5 {
            clock = Recorder::default()
        }
        let (from, to, text) = if i % 2 == 0 { (full, reduced, changed.as_str()) } else { (reduced, full, original) };
        let edit = Edit::new(&view, 0, start..start + from.len(), to);
        let update = clock.time("edit", || session.edit(edit))?;
        let expected = &references[i % 2];
        view = update.snapshot;
        assert!(view.pages().eq(expected.pages()), "stale page in {} at edit {i}", row["key"]);
        assert_eq!(view.diagnostics(), expected.diagnostics());
        probe(&view, Position::new(0, start + 2), &mut clock);
        if let Some(at) = text.find("shore.") {
            let pos = Position::new(0, at + 2);
            let caret = |v: &Snapshot| v.caret(pos, Affinity::Downstream).unwrap().center();
            assert_eq!(caret(&view), caret(expected));
            assert_eq!(view.caret_at(0, caret(&view)).unwrap().position(), pos);
        }
        if i >= 5 {
            let s = view.statistics();
            work.push([update.damage.len(), s.measured, s.composed_pages, s.reused_pages]);
        }
    }
    Ok(json!({"key":row["key"],"times":clock.samples,"allocations":clock.requests,"bytes":clock.bytes,"work":work}))
}
