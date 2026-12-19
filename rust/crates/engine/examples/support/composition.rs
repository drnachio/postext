//! Measure only after the reference comparison succeeds. Project and
//! font registration are outside the measured operation on both hosts.
use postext_engine::{Document, Engine, Result};
use serde_json::{Value, json};
use std::hint::black_box;
use std::time::Instant;

#[path = "allocations.rs"]
mod allocations;

pub fn measure(engine: &Engine, doc: &Document, id: &Value) -> Result<()> {
    if !std::env::args().skip(1).any(|s| s == "--bench") {
        return Ok(());
    }
    let mut time = Vec::with_capacity(101);
    let mut requests = Vec::with_capacity(101);
    let mut bytes = Vec::with_capacity(101);
    for trial in 0..106 {
        let start = allocations::totals();
        let now = Instant::now();
        let result = black_box(engine.compose(black_box(doc))?);
        let ms = now.elapsed().as_secs_f64() * 1000.;
        let end = allocations::totals();
        if trial >= 5 {
            time.push(ms);
            requests.push(end.0 - start.0);
            bytes.push(end.1 - start.1);
        }
        drop(result);
    }
    time.sort_by(f64::total_cmp);
    requests.sort_unstable();
    bytes.sort_unstable();
    println!(
        "{}",
        json!({"id":id,"warmup":5,"n":101,"unit":"ms","p50":time[50],"p95":time[95],"p99":time[99],
        "allocationsP50":requests[50],"allocatedBytesP50":bytes[50]})
    );
    Ok(())
}
