//! Measure independent PDF streams on a retained mixed book. The path
//! argument is for the verifier. Export itself only returns bytes.
#[cfg(feature = "pdf")]
mod support;
#[cfg(feature = "pdf")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CONFIG_VERSION, CancellationToken, Engine, ExportOptions, Format, Metadata, OpenOptions};
    use serde_json::json;
    use std::{
        collections::BTreeMap, env, fmt::Write, fs::OpenOptions as Files, io::Write as _, sync::Arc, time::Instant,
    };

    let mut args = env::args().skip(1);
    let output = args.next().ok_or("pass a new output file")?;
    let count = args.next().ok_or("pass the page count")?.parse::<usize>()?;
    let rounds = args.next().as_deref().unwrap_or("101").parse::<usize>()?;
    assert!((1..=5000).contains(&count) && (1..=1001).contains(&rounds));
    let warmup = if rounds > 5 { 5 } else { 1 };
    let mut source = String::new();
    for i in 1..=count {
        if i > 1 {
            source.push_str("\n\n:::pagebreak\n\n");
        }
        write!(
            source,
            ":::paragraphs{{style=first}}\n{} at station {i}. The *morning train* followed a river between two hills. At the old bridge we stopped to count the arches and draw a plan of the town.\n:::\n\n",
            ["Half past six", "Light fell", "“Meet me", "A train", "Ball games", "Hall doors"][i % 6]
        )?;
        match i % 4 {
            0 => source.push_str("![An arch over a river](map.svg)"),
            1 => write!(
                source,
                "| Stop | Minute |\n| --- | ---: |\n| River | {} |\n| Park | {} |",
                i % 60,
                (i + 7) % 60
            )?,
            2 => source
                .push_str("We heard the birds sing in the distance. [Listen to the choir](https://example.org/birds)."),
            _ => source.push_str("Rain fell over the dark windows. **Three** blue seats were empty."),
        }
    }
    let svg=br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><path d="M5 80 Q100 0 195 80" fill="none" stroke="#404040" stroke-width="8"/><path d="M0 94 H200" stroke="#146078" stroke-width="8"/></svg>"##;
    let manifest = json!({"version":2,"id":"river","name":"Near the river","locale":"en-us",
        "configVersion":CONFIG_VERSION,"config":{
            "layout":{"layoutType":"single"},"locale":"en-us",
            "paragraphStyles":[{"id":"first","dropCap":{"lines":2,"punctuation":"hang"}}],
            "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}},
        "chapters":[{"file":"notes.md","title":""}],
        "resources":[{"id":"map","kind":"svg","file":"resources/map.svg",
                     "typeId":"figure","width":200,"height":100}]});
    let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
        ("notes.md".into(), Arc::from(source.into_bytes())),
        ("resources/map.svg".into(), Arc::from(&svg[..])),
    ]);
    let mut engine = Engine::with_fonts(support::fonts()?);
    engine.options_mut().strict_fonts = true;
    let doc = OpenOptions::default().from_provider(Arc::new(files))?;
    let clock = Instant::now();
    let view = engine.compose(&doc)?;
    let compose = clock.elapsed().as_secs_f64() * 1000.;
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
    let options = ExportOptions {
        metadata: Metadata {
            identifier: "urn:uuid:44775d4e-7b35-4d94-8a13-8c3cc2526789".into(),
            modified: "2026-01-01T00:00:00Z".into(),
            ..Default::default()
        },
        ..Default::default()
    };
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
