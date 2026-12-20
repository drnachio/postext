//! Separate session creation, first composition, repeated full composition
//! and a retained-session edit. All input, fonts and controls are local.
#[path = "support/allocations.rs"]
mod allocations;
mod support;
use postext_engine::{Chapter, Document, Edit, Engine, FontDescriptor, Result, Snapshot};
use serde_json::json;
use std::{hint::black_box, time::Instant};

#[derive(Default)]
struct Samples {
    micros: Vec<f64>,
    calls: Vec<u64>,
    bytes: Vec<u64>,
}
impl Samples {
    fn take<T>(&mut self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        let before = allocations::totals();
        let now = Instant::now();
        let value = black_box(f()?);
        let elapsed = now.elapsed().as_secs_f64() * 1e6;
        let after = allocations::totals();
        self.micros.push(elapsed);
        self.calls.push(after.0 - before.0);
        self.bytes.push(after.1 - before.1);
        Ok(value)
    }
    fn report(mut self, case: &str, stage: &str, view: &Snapshot) {
        let t = &mut self.micros[5..];
        t.sort_unstable_by(f64::total_cmp);
        let calls = &mut self.calls[5..];
        calls.sort_unstable();
        let bytes = &mut self.bytes[5..];
        bytes.sort_unstable();
        println!(
            "{}",
            json!({"id":case,"stage":stage,"warmup":5,"n":t.len(),"unit":"us",
            "p50":t[50],"p95":t[95],"p99":t[99],"allocationsP50":calls[50],"allocatedBytesP50":bytes[50],
            "pages":view.page_count(),"widthCentiPx":support::px(view.page(0).unwrap().bounds.width)})
        );
    }
}

fn run(engine: &Engine, name: &str, src: &str) -> Result<()> {
    let doc = Document::book(
        "Bench",
        "en",
        vec![Chapter::new("x.md", "", src)],
        json!({
            "page":{"width":{"value":300,"unit":"pt"},"height":{"value":400,"unit":"pt"},
            "margins":{"top":{"value":24,"unit":"pt"},"right":{"value":24,"unit":"pt"},"bottom":{"value":24,"unit":"pt"},"left":{"value":24,"unit":"pt"}}},
            "layout":{"layoutType":"single"}
        }),
    )?;
    let reference = engine.compose(&doc)?;
    let offset = src.find("test").unwrap();
    let mut setup = Samples::default();
    let mut initial = Samples::default();
    let mut full = Samples::default();
    let mut edit = Samples::default();
    let mut cold = None;
    for _ in 0..106 {
        let mut session = setup.take(|| engine.session(doc.clone()))?;
        let first = initial.take(|| session.compose())?;
        let second = full.take(|| session.compose())?;
        let change = edit.take(|| session.edit(Edit::new(&second, 0, offset..offset + 4, "best")))?;
        assert!(reference.pages().eq(first.pages()) && reference.pages().eq(second.pages()));
        let target = match &cold {
            Some(result) => result,
            None => cold.insert(engine.compose(change.snapshot.document())?),
        };
        assert!(target.pages().eq(change.snapshot.pages()));
        assert_eq!(target.diagnostics(), change.snapshot.diagnostics());
    }
    for (stage, samples) in [("session", setup), ("initial", initial), ("repeat", full), ("edit", edit)] {
        samples.report(name, stage, &reference);
    }
    Ok(())
}
fn main() -> Result<()> {
    let mut engine = Engine::with_fonts(support::fonts()?);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public/fonts");
    for (suffix, weight) in [("Regular", 400), ("Bold", 700)] {
        let bytes = std::fs::read(path.join(format!("JetBrainsMono-{suffix}.ttf"))).unwrap();
        for italic in [false, true] {
            engine.register_font(FontDescriptor::new("Source Code Pro").style(weight, italic), bytes.clone())?;
        }
    }
    run(&engine, "prose", "A test of typesetting.")?;
    run(&engine, "row", "~~~\nlet test = 1;\n~~~")?;
    let rows = (1..=73).map(|i| format!("  row {i} = test;\n")).collect::<String>();
    run(&engine, "listing", &format!("~~~\n{rows}~~~"))?;
    run(&engine, "mixed", &format!("A test.\n\n~~~\n{rows}~~~\n\nAfterwards."))?;
    Ok(())
}
