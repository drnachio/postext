//! Repeated publication from a retained view. The harness writes one
//! artifact outside the timed interval for independent inspection.
#[cfg(all(feature = "pdf", feature = "raster", not(target_arch = "wasm32")))]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(all(feature = "pdf", feature = "raster"))]
#[path = "support/title_fixture.rs"]
mod input;

/// Independent inputs for Word returns. No positions or exchange
/// data from either original writer enter the composer.
#[cfg(all(feature = "pdf", feature = "raster"))]
fn samples(words: bool, suite: u32) -> Vec<(String, serde_json::Value)> {
    use serde_json::{Value, json};
    let base = input::fixture();
    if !words {
        return vec![("page".into(), base.clone()), ("column".into(), base)];
    }
    let input = match suite {
        9 => include_str!("../../../migration/openers/note-publications.json"),
        7 | 8 => include_str!("../../../migration/openers/word-bidi.json"),
        5 | 6 => include_str!("../../../migration/openers/word-fit.json"),
        4 => include_str!("../../../migration/openers/word-proofs.json"),
        3 => include_str!("../../../migration/openers/word-tabs.json"),
        2 => include_str!("../../../migration/openers/word-sections.json"),
        1 => include_str!("../../../migration/openers/word-boxes.json"),
        _ => include_str!("../../../migration/openers/figure-words.json"),
    };
    let cases: std::collections::BTreeMap<String, Value> = serde_json::from_str(input).unwrap();
    cases
        .into_iter()
        .map(|(name, row)| {
            let mut v = base.clone();
            v["markdown"] = row["markdown"].clone();
            if suite == 6 {
                v["trueBold"] = true.into();
            }
            if let Some(config) = row["config"].as_object() {
                v["config"].as_object_mut().unwrap().extend(config.clone());
            }
            if suite == 8 {
                // Word 1.x takes its publication language from the
                // document config. Keep suite 7 as the English override.
                v["outputLocale"] = v["config"]["locale"].clone();
            }
            if let Some(first) = row["first"].as_object() {
                let level = &mut v["config"]["headings"]["levels"][0];
                level["span"] = "column".into();
                level.as_object_mut().unwrap().extend(first.clone());
                v["firstSpan"] = level["span"].clone();
            }
            let art = &mut v["resources"][0];
            art["caption"] = "Catalog entry.".into();
            art["note"] = "Catalog note.".into();
            art["bitmap"]["height"] = 64.into();
            art["placement"] = json!({"position":row["position"]});
            (name, v)
        })
        .collect()
}

#[cfg(all(feature = "pdf", feature = "raster"))]
fn outputs() -> [(&'static str, postext_engine::Format); 14] {
    use postext_engine::Format;
    [
        ("ua1.pdf", Format::Pdf),
        ("ua2.pdf", Format::Pdf),
        ("basic.pdf", Format::Pdf),
        ("flow.epub", Format::Epub),
        ("fixed.epub", Format::EpubFixed),
        ("fixed.html", Format::Html),
        ("flow.html", Format::HtmlReflowable),
        ("page.svg", Format::Svg),
        ("page.png", Format::Png),
        ("book.idml", Format::Idml),
        ("book.docx", Format::Docx),
        ("facsimile.docx", Format::DocxFacsimile),
        ("manuscript.docx", Format::DocxSemantic),
        ("embedded.docx", Format::DocxFacsimile),
    ]
}

#[cfg(all(feature = "pdf", feature = "raster", target_arch = "wasm32"))]
#[path = "support/title_wasm.rs"]
mod wasm;

#[cfg(all(feature = "pdf", feature = "raster", target_arch = "wasm32"))]
fn main() {}

#[cfg(all(feature = "pdf", feature = "raster", not(target_arch = "wasm32")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::CancellationToken;
    use serde_json::json;
    use std::{env, fs, path::PathBuf, time::Instant};
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let smoke = env::args_os().any(|a| a == "--smoke");
    let cancel = CancellationToken::new();
    let tall = env::args_os().any(|a| a == "--tall-pages");
    let pages = tall || env::args_os().any(|a| a == "--tab-pages");
    let bidi = env::args_os().any(|a| a == "--bidi");
    let fit = bidi || env::args_os().any(|a| a == "--word-fit");
    let suite = if tall {
        9
    } else if bidi {
        if env::args_os().any(|a| a == "--source-locale") { 8 } else { 7 }
    } else if fit {
        if env::args_os().any(|a| a == "--true-bold") { 6 } else { 5 }
    } else if env::args_os().any(|a| a == "--proofs") {
        4
    } else if pages || env::args_os().any(|a| a == "--tabs") {
        3
    } else if env::args_os().any(|a| a == "--sections") {
        2
    } else {
        u32::from(env::args_os().any(|a| a == "--callouts"))
    };
    let words = suite != 0 || env::args_os().any(|a| a == "--figure-words");
    let mut results = vec![];
    for (span, sample) in samples(words, suite) {
        let (engine, doc) = input::book(if words { "column" } else { &span }, &sample)?;
        let view = engine.compose(&doc)?;
        if !words {
            assert_eq!(view.page_count(), 2);
        }
        let dir = out.join(&span);
        fs::create_dir(&dir)?;
        for (file, format) in outputs() {
            if fit {
                if !matches!(file, "facsimile.docx" | "embedded.docx") {
                    continue;
                }
            } else if pages {
                if !matches!(file, "ua1.pdf" | "fixed.epub" | "flow.epub" | "fixed.html" | "book.idml") {
                    continue;
                }
            } else if words && !matches!(file, "book.docx" | "manuscript.docx" | "facsimile.docx") {
                continue;
            }
            let options = input::options(&sample, file);
            let run = || view.export_with(format, &options, &cancel, |_| {});
            let first = run()?;
            assert!(!first.bytes.is_empty());
            fs::write(dir.join(file), &first.bytes)?;
            fs::write(dir.join(format!("{file}.log")), format!("{:?}", first.diagnostics))?;
            let mut row = json!({"span":span,"file":file,"bytes":first.bytes.len(),
                "crc32":postext_compress::crc32(&first.bytes)});
            if !smoke {
                let mut times = Vec::with_capacity(101);
                let mut alloc = Vec::with_capacity(101);
                let mut bytes = Vec::with_capacity(101);
                for i in -4..101 {
                    let before = allocations::totals();
                    let t = Instant::now();
                    let output = run()?;
                    let ms = t.elapsed().as_secs_f64() * 1000.;
                    let end = allocations::totals();
                    assert!(first.bytes == output.bytes, "unstable {file} for {span}");
                    assert_eq!(first.diagnostics, output.diagnostics, "unstable diagnostics for {file} for {span}");
                    if i >= 0 {
                        times.push(ms);
                        alloc.push(end.0 - before.0);
                        bytes.push(end.1 - before.1);
                    }
                }
                times.sort_by(f64::total_cmp);
                alloc.sort_unstable();
                bytes.sort_unstable();
                row["p50"] = times[50].into();
                row["p95"] = times[95].into();
                row["p99"] = times[99].into();
                row["allocations"] = alloc[50].into();
                row["allocatedBytes"] = bytes[50].into();
            }
            results.push(row);
        }
    }
    let report = json!({"engine":"rust","unit":"ms","samples":if smoke{0}else{101},
        "warmups":if smoke{0}else{5},"results":results});
    fs::write(out.join("report.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(not(all(feature = "pdf", feature = "raster")))]
fn main() {
    eprintln!("enable --features pdf,raster");
}
