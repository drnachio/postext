//! Publish the archival controls using only Rust and the pinned fixture files.
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, FontDescriptor, Format};
    use serde_json::{Value, json};
    use std::{
        env, fs,
        io::{self, BufRead},
        path::{Path, PathBuf},
        sync::Arc,
        time::Instant,
    };
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let bench = env::args().any(|a| a == "--bench");
    let inspect = env::args().any(|a| a == "--inspect");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public");
    let face: Arc<[u8]> = fs::read(root.join("fonts/Lora-Regular.ttf"))?.into();
    let press: Arc<[u8]> = fs::read(root.join("icc/fogra39.icc"))?.into();
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                engine.register_font(FontDescriptor::new(family).style(weight, italic), face.clone())?;
            }
        }
    }
    let mut times = vec![];
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let id = input["id"].as_str().ok_or("missing id")?;
        assert!(!id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
        let fm = input["metadata"].as_object().ok_or("missing metadata")?;
        let title = fm["title"].as_str().ok_or("missing title")?;
        let source = input["markdown"].as_str().ok_or("missing markdown")?;
        let now = Instant::now();
        let doc = if let Some(svg) = input["svg"].as_str() {
            use postext_engine::{CONFIG_VERSION, OpenOptions};
            use std::collections::BTreeMap;
            let manifest = json!({"version":2,"id":"art","name":title,"locale":"en-us",
                "configVersion":CONFIG_VERSION,"config":input["config"],
                "chapters":[{"file":"thesis.md","title":""}],
                "resources":[{"id":"map","kind":"svg","file":"resources/map.svg",
                    "typeId":"figure","width":200,"height":100}]});
            let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
                ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
                ("thesis.md".into(), Arc::from(source.as_bytes())),
                ("resources/map.svg".into(), Arc::from(svg.as_bytes())),
            ]);
            OpenOptions::default().from_provider(Arc::new(files))?
        } else {
            Document::book(title, "en-us", vec![Chapter::new("thesis.md", "", source)], input["config"].clone())?
        }
        .with_chapter_metadata(0, input["metadata"].clone())?;
        let view = engine.compose(&doc)?;
        let layout = now.elapsed().as_secs_f64() * 1000.;
        let mut options = ExportOptions::default();
        options.pdf.outlines = input["options"]["outlines"].as_bool();
        options.pdf.page_negative = input["options"]["pageNegative"].as_bool().unwrap_or(false);
        options.metadata.modified = input["date"].as_str().ok_or("missing date")?.into();
        if input["config"]["print"].is_object() {
            options.pdf.output_profile = Some(press.clone())
        }
        if inspect {
            eprintln!("{id} {:?} {:?}", view.diagnostics(), view.styles().page);
            for p in view.pages() {
                for (f, l) in p.lines() {
                    eprintln!(
                        "{:?} {:?} {:?} {:?} {} {}",
                        f.role,
                        l.role,
                        l.text(),
                        l.bounds,
                        l.baseline(),
                        l.line.glyphs.len()
                    );
                    if l.text().contains("Total") {
                        eprintln!("{:?}", view.resolved_text(f.block).map(|t| &t.spans));
                        for run in l.line.runs.iter() {
                            eprintln!(
                                "{:?} {:?} {} {} {}",
                                &l.text()[run.text.clone()],
                                run.span,
                                run.start,
                                run.advance,
                                run.size
                            )
                        }
                    }
                }
            }
        }
        let call = || view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {});
        let start = Instant::now();
        let result = call().map_err(|e| format!("{id}: {e}"))?;
        let time = start.elapsed().as_secs_f64() * 1000.;
        fs::write(out.join(format!("{id}.pdf")), &result.bytes)?;
        let mut stats = json!({"id":id,"pages":view.page_count(),"size":result.bytes.len(),"layout":layout,"publish":time,"warnings":result.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>()});
        assert_eq!(result.bytes, call()?.bytes);
        if bench
            && matches!(
                id.get(..2),
                Some("04" | "12" | "13" | "23" | "34" | "36" | "52" | "56" | "60" | "63" | "71" | "76" | "90")
            )
        {
            let mut times = vec![];
            for _ in 0..101 {
                let start = Instant::now();
                let pdf = call()?;
                times.push(start.elapsed().as_secs_f64() * 1000.);
                assert_eq!(pdf.bytes, result.bytes);
            }
            stats["samples"] = times.into();
        }
        times.push(stats);
    }
    println!("{}", json!({"engine":"rust","times":times}));
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable --features pdf");
    std::process::exit(2)
}
