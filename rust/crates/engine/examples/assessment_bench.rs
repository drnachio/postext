//! Use the same input sequence as the reference programs. The assessment
//! measurement includes composition and projection for the digital player.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, Document, Engine, FontDescriptor, Result, Styles, format_numeral};
use serde_json::{Value, json};
use std::hint::black_box;
use std::time::Instant;

fn measure(warmup: usize, mut operation: impl FnMut(usize) -> Result<()>) -> Result<Value> {
    let mut samples = Vec::new();
    let mut requests = Vec::new();
    let mut bytes = Vec::new();
    for i in 0..warmup + 101 {
        let before = allocations::totals();
        let start = Instant::now();
        operation(i)?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        let end = allocations::totals();
        if i >= warmup {
            samples.push(ms);
            requests.push(end.0 - before.0);
            bytes.push(end.1 - before.1);
        }
    }
    samples.sort_by(f64::total_cmp);
    requests.sort_unstable();
    bytes.sort_unstable();
    Ok(json!({"trials":samples.len(),"p50":samples[50],"p95":samples[95],"p99":samples[99],
        "allocationsP50":requests[50],"allocatedBytesP50":bytes[50]}))
}
fn main() -> Result<()> {
    let mut engine = Engine::new();
    engine.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )?;
    engine.register_font(
        FontDescriptor::new("Open Sans").style(600, false),
        include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-600.ttf").as_slice(),
    )?;
    let rows: Value = serde_json::from_str(include_str!("../../../migration/baseline/exercises.json")).unwrap();
    let exercises = measure(5, |i| {
        let row = &rows["cases"][i % 4];
        let doc = Document::book(
            "Nature",
            "en",
            vec![Chapter::new("input.md", "", row["markdown"].as_str().unwrap())],
            row["config"].clone(),
        )?;
        let view = engine.compose(&doc)?;
        let ex = view.exercises();
        for r in ex.all() {
            black_box(r.interchange(ex.digital.answers, Some(view.source(r.start).unwrap().start.utf16)));
        }
        black_box(ex.digital.interchange());
        Ok(())
    })?;
    let grids: Value = serde_json::from_str(include_str!("../../../migration/baseline/grid.json")).unwrap();
    let grid = measure(10, |_| {
        for c in grids["cases"].as_array().unwrap() {
            let cfg = &c["config"];
            black_box(Styles::resolve(cfg, cfg["locale"].as_str().unwrap_or("en"))?.grid);
        }
        Ok(())
    })?;
    let series: Value = serde_json::from_str(include_str!("../../../migration/baseline/numerals.json")).unwrap();
    let counters = measure(10, |_| {
        let mut records = Vec::new();
        for k in series["formats"].as_array().unwrap() {
            let fmt = k.as_str().unwrap();
            let out: Vec<_> = series["inputs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| {
                    let n = n.as_i64().unwrap();
                    (n <= 15000 || !fmt.contains("roman")).then(|| format_numeral(n, fmt))
                })
                .collect();
            records.push(out);
        }
        black_box(records);
        Ok(())
    })?;
    println!("{}", json!({"exercises":exercises,"fullStylesForGrid":grid,"counters":counters}));
    Ok(())
}
