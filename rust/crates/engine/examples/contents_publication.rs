//! Measure publication from one retained edition with two generated
//! lists (default), detached initials (--initials) or aligned fields (--fields).
#[cfg(feature = "pdf")]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, Chapter, Document, Engine, ExportOptions, FontDescriptor, Format, Metadata,
    };
    use serde_json::{Value, json};
    use std::{
        env, fs,
        path::{Path, PathBuf},
        sync::Arc,
        time::Instant,
    };
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let initials = env::args_os().any(|a| a == "--initials");
    let fields = env::args_os().any(|a| a == "--fields");
    let v: Value = serde_json::from_str(if fields {
        include_str!("../../../migration/fields-book.json")
    } else if initials {
        include_str!("../../../migration/initial-book.json")
    } else {
        include_str!("../../../migration/contents-book.json")
    })?;
    let field = |k: &str| v[k].as_str().unwrap();
    let mut engine = Engine::new();
    let face: Arc<[u8]> =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public/fonts/Lora-Regular.ttf"))?.into();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                engine.register_font(FontDescriptor::new(family).style(weight, italic), face.clone())?;
            }
        }
    }
    let mut options = ExportOptions {
        embed_fonts: false,
        metadata: Metadata {
            title: field("title").into(),
            identifier: field("identifier").into(),
            language: field("language").into(),
            modified: field("date").into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let cancel = CancellationToken::new();
    let mut stats = vec![];
    let smoke = env::args_os().any(|a| a == "--smoke");
    for (profile, conf) in
        [("ua1", v["config"]["pdfGeneration"]["conformance"].clone()), ("ua2", json!(["pdfa-4", "pdfua-2"]))]
    {
        let mut config = v["config"].clone();
        config["pdfGeneration"]["conformance"] = conf;
        let doc = Document::book(
            field("title"),
            field("language"),
            vec![Chapter::new("x.md", "", field("markdown"))],
            config,
        )?;
        let view = engine.compose(&doc)?;
        let locations = view
            .reading_order()
            .filter_map(|r| {
                let e = r.first.contents_entry()?;
                Some(json!([r.location.page, &*e.title, view.contents_destination(r.first).map(|p| p.page)]))
            })
            .collect::<Vec<_>>();
        let mut data = vec![];
        for (name, fmt) in [
            ("book.html", Format::Html),
            ("flow.html", Format::HtmlReflowable),
            ("flow.epub", Format::Epub),
            ("fixed.epub", Format::EpubFixed),
            ("book.pdf", Format::Pdf),
        ] {
            if profile == "ua2" && name != "book.pdf" {
                continue;
            }
            options.embed_fonts = matches!(fmt, Format::Pdf);
            let run = || view.export_with(fmt, &options, &cancel, |_| {});
            let first = run()?;
            fs::write(out.join(format!("{profile}-{name}")), &first.bytes)?;
            if smoke {
                continue;
            }
            let mut ms = Vec::with_capacity(101);
            let mut alloc = vec![];
            for n in -4..101 {
                let s = allocations::totals();
                let t = Instant::now();
                let output = run()?;
                let elapsed = t.elapsed().as_secs_f64() * 1000.;
                let end = allocations::totals();
                assert!(output.bytes == first.bytes, "non-deterministic publication");
                if n >= 0 {
                    ms.push(elapsed);
                    alloc.push((end.0 - s.0, end.1 - s.1))
                }
            }
            ms.sort_by(f64::total_cmp);
            alloc.sort_unstable();
            data.push(json!({"name":name,"bytes":first.bytes.len(),"crc32":postext_compress::crc32(&first.bytes),
                "p50":ms[50],"p95":ms[95],"p99":ms[99],"allocations":alloc[50].0,"allocatedBytes":alloc[50].1}));
        }
        let mut record = json!({"profile":profile,"pages":view.page_count(),"links":locations,"data":data});
        if initials {
            record["initials"] = Value::Array(
                view.pages()
                    .flat_map(|p| {
                        p.fragments.iter().filter_map(move |f| {
                            let cap = f.opening.as_ref()?.initial.as_ref()?;
                            Some(json!([
                                p.index,
                                &*cap.word,
                                cap.word_rest,
                                cap.hanging.as_ref().map_or("", |h| &*h.text),
                                &*cap.letter.text,
                                cap.lines,
                                cap.sink
                            ]))
                        })
                    })
                    .collect(),
            );
        }
        if fields {
            let mut positions = vec![];
            for page in view.pages() {
                for (_, line) in page.lines() {
                    for t in line.line.tabs() {
                        let leader = t.leader.as_ref().map(|l| {
                            let (kind, text) = match &l.kind {
                                postext_engine::TabLeaderKind::Text(s) => ("text", s.as_ref()),
                                postext_engine::TabLeaderKind::Rule => ("rule", ""),
                            };
                            json!([kind, text, l.start, l.width])
                        });
                        positions.push(json!([page.index, t.align.as_str(), t.at, t.start, t.end, leader]));
                    }
                }
            }
            record["positions"] = Value::Array(positions);
        }
        stats.push(record);
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"engine":"rust","unit":"ms","n":if smoke{0}else{101},"warmup":if smoke{0}else{5},"results":stats})
        )?
    );
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable pdf")
}
