//! Measure independent PDF streams on a retained mixed book. The path
//! argument is for the verifier. Export itself only returns bytes.
#[cfg(feature = "pdf")]
#[path = "support/stations.rs"]
mod stations;
#[cfg(feature = "pdf")]
mod support;
#[cfg(feature = "pdf")]
#[path = "support/timings.rs"]
mod timings;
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
    let warmup = if rounds > 5 { 5 } else { 1 };
    let (view, options, compose) = stations::book(count)?;
    let mut codes = std::collections::BTreeMap::new();
    for issue in view.diagnostics() {
        *codes.entry(issue.code).or_insert(0usize) += 1;
    }
    let placed = view.reading_order().filter(|item| item.initial().is_some()).count();
    let mut pictures = 0;
    let mut tables = 0;
    for page in view.pages() {
        for f in page.fragments.iter() {
            match f.object.as_deref() {
                Some(postext_engine::vdt::Object::Image(_)) => pictures += 1,
                Some(postext_engine::vdt::Object::Table(_)) => tables += 1,
                _ => (),
            }
        }
    }
    assert_eq!(view.page_count(), count);
    assert_eq!(placed, count);
    assert_eq!(pictures, count / 4);
    assert_eq!(tables, count.div_ceil(4));
    let token = CancellationToken::new();
    let export = || view.export_with(Format::Pdf, &options, &token, |_| {});
    let reference = export()?;
    for _ in 1..warmup {
        assert!(export()?.bytes == reference.bytes);
    }
    let mut timer = timings::Recorder::default();
    for _ in 0..rounds {
        let pdf = timer.time("export", export)?;
        assert!(pdf.bytes == reference.bytes);
        assert_eq!(pdf.diagnostics.len(), reference.diagnostics.len());
    }
    Files::new().create_new(true).write(true).open(output)?.write_all(&reference.bytes)?;
    println!(
        "{}",
        json!({"pages":count,"warmup":warmup,"n":rounds,"pagesWithInitial":placed,
        "sheetWidthHundredths":support::px(view.page(0).unwrap().bounds.width),"pictures":pictures,"tables":tables,
        "composeMs":compose,"bytes":reference.bytes.len(),"issues":codes,
        "exportIssues":reference.diagnostics.len(),"ms":timer.samples["export"],"calls":timer.requests["export"],
        "allocated":timer.bytes["export"]})
    );
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable pdf");
}
