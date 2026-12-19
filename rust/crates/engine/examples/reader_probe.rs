//! Export retained reading fixtures, optionally timing them after warmup.
#[cfg(feature = "publication")]
#[allow(dead_code)]
mod support;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Metadata};
    use serde_json::{Value, json};
    use std::{path::PathBuf, time::Instant};
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let target = PathBuf::from(args.first().ok_or("expected an output folder")?);
    let bench = args.iter().any(|a| a == "--bench");
    let lantern = args.iter().any(|a| a == "--lantern");
    let mut options = ExportOptions::default();
    let view = if lantern {
        let e = Engine::new();
        options.metadata.modified = "2024-01-01T00:00:00Z".into();
        e.compose(&e.open(&include_bytes!("../../../../docs/examples/open-bundle/lantern.postext")[..])?)?
    } else {
        let v: Value = serde_json::from_str(include_str!("../../../migration/baseline/reader-bundle-wasm.json"))?;
        let m = &v["metadata"];
        options.embed_fonts = false;
        options.metadata = Metadata {
            title: m["title"].as_str().unwrap().into(),
            creators: vec![m["creators"][0].as_str().unwrap().into()],
            identifier: m["identifier"].as_str().unwrap().into(),
            language: m["language"].as_str().unwrap().into(),
            modified: m["modified"].as_str().unwrap().replace(".000Z", "Z"),
            ..Default::default()
        };
        let chapters = v["chapters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, c)| Chapter::new(format!("{i}.md"), "", c.as_str().unwrap()))
            .collect();
        let d = Document::book(&options.metadata.title, "en", chapters, v["config"].clone())?;
        Engine::with_fonts(support::fonts()?).compose(&d)?
    };
    let mut measurements = vec![];
    std::fs::create_dir_all(&target)?;
    let token = CancellationToken::new();
    for (id, fmt) in [
        ("book.html", Format::Html),
        ("flow.html", Format::HtmlReflowable),
        ("flow.epub", Format::Epub),
        ("fixed.epub", Format::EpubFixed),
    ] {
        let run = || view.export_with(fmt, &options, &token, |_| {});
        let file = run()?;
        std::fs::write(target.join(id), &file.bytes)?;
        eprintln!("{id} {} bytes {:?}", file.bytes.len(), file.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>());
        if !bench {
            continue;
        }
        for _ in 1..5 {
            assert!(file.bytes == run()?.bytes)
        }
        let mut ms = Vec::with_capacity(101);
        for _ in 0..101 {
            let now = Instant::now();
            let data = run()?;
            ms.push(now.elapsed().as_secs_f64() * 1000.);
            assert!(file.bytes == data.bytes)
        }
        ms.sort_by(f64::total_cmp);
        measurements.push(json!({"id":id,"bytes":file.bytes.len(),"p50":ms[50],"p95":ms[95],"p99":ms[99]}));
    }
    if bench {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"engine":"rust","unit":"ms","n":101,"warmup":5,"pages":view.page_count(),"measurements":measurements})
            )?
        )
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication")
}
