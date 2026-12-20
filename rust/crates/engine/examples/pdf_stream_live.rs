//! Count live heap separately from the wall-time probe. Pass a new
//! output path, number of pages, and number of exports after warmup.
#[cfg(feature = "pdf")]
#[path = "support/live.rs"]
mod live;
#[cfg(feature = "pdf")]
#[path = "support/stations.rs"]
mod stations;
#[cfg(feature = "pdf")]
mod support;

#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Format};
    use serde_json::json;
    use std::{env, fs::OpenOptions as Files, io::Write as _};
    let mut args = env::args().skip(1);
    let output = args.next().ok_or("pass a new output file")?;
    let count = args.next().ok_or("pass the page count")?.parse::<usize>()?;
    let rounds = args.next().as_deref().unwrap_or("101").parse::<usize>()?;
    assert!((1..=5000).contains(&count) && (1..=1001).contains(&rounds));
    let reuse = args.any(|arg| arg == "--reuse");
    let mut buffer = Vec::new();
    let warmup = if rounds > 5 { 5 } else { 1 };
    let mut samples = Vec::with_capacity(warmup + rounds - 1);
    let (view, options, compose) = stations::book(count)?;
    assert_eq!(view.page_count(), count);
    assert!(view.diagnostics().is_empty());
    let token = CancellationToken::new();
    let export = || view.export_with(Format::Pdf, &options, &token, |_| {});
    let book = live::reset();
    let reference = export()?;
    let first = live::peak();
    assert!(reference.diagnostics.is_empty());
    for _ in 1..warmup + rounds {
        let start = live::reset();
        let diagnostics = if reuse {
            view.export_pdf_into(&mut buffer, &options, &token, |_| {})?
        } else {
            let out = export()?;
            buffer = out.bytes;
            out.diagnostics
        };
        let peak = live::peak();
        let held = live::current();
        assert!(reference.bytes == buffer && diagnostics.is_empty());
        let capacity = buffer.capacity();
        drop(diagnostics);
        if !reuse {
            buffer = Vec::new();
        }
        let end = live::current();
        samples.push([start, peak, held, end, capacity as u64]);
    }
    Files::new().create_new(true).write(true).open(output)?.write_all(&reference.bytes)?;
    let len = reference.bytes.len();
    let cap = reference.bytes.capacity();
    drop(reference);
    drop(buffer);
    let end = live::current();
    println!(
        "{}",
        json!({"reuse":reuse,"pages":count,"warmup":warmup,"n":rounds,"composeMs":compose,
        "sheetWidthHundredths":support::px(view.page(0).unwrap().bounds.width),
        "bytes":len,"capacity":cap,"book":book,"first":first,"end":end,"live":samples})
    );
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable pdf");
}
